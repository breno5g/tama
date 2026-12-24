//! Opens a file that Claude mentioned.

use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use tokio::fs::File;
use tokio::io::AsyncReadExt;
use tokio::process::Command;

use crate::git::Repository;

const TEXT_LIMIT_BYTES: u64 = 512 * 1024;
/// It is looked at more than read, often has its images inside, and half of one shows nothing.
const HTML_LIMIT_BYTES: u64 = 8 * 1024 * 1024;
const IMAGE_LIMIT_BYTES: u64 = 20 * 1024 * 1024;
const PDF_TIMEOUT: Duration = Duration::from_secs(20);
const PDF_DPI: &str = "130";

#[derive(Debug, PartialEq)]
pub enum Content {
    Text { path: PathBuf, text: String, is_clipped: bool },
    Image { kind: &'static str, bytes: Vec<u8> },
    /// "video" or "audio", to be played while it downloads.
    Media { path: PathBuf, kind: &'static str },
    Pdf { path: PathBuf, pages: u32 },
}

/// `mentioned` as Claude wrote it: absolute, from `~`, from `dir`, or only the
/// end of the path of a file in the repository.
pub async fn read(dir: &Path, mentioned: &str) -> io::Result<Content> {
    let path = find(dir, mentioned).await.ok_or_else(|| io::Error::other("no_file"))?;
    let file = File::open(&path).await?;
    let size = file.metadata().await?.len();
    let mut bytes = Vec::new();
    let limit = if path.extension().is_some_and(|kind| kind.eq_ignore_ascii_case("html")) { HTML_LIMIT_BYTES } else { TEXT_LIMIT_BYTES };
    let mut reader = file.take(limit);
    reader.read_to_end(&mut bytes).await?;
    if let Some(kind) = image_kind(&bytes) {
        if size > IMAGE_LIMIT_BYTES {
            return Err(io::Error::other("too_big"));
        }
        reader.set_limit(IMAGE_LIMIT_BYTES);
        reader.read_to_end(&mut bytes).await?;
        return Ok(Content::Image { kind, bytes });
    }
    if let Some(kind) = media_kind(&bytes) {
        return Ok(Content::Media { path, kind });
    }
    if bytes.starts_with(b"%PDF-") {
        return Ok(Content::Pdf { pages: pdf_pages(&path).await?, path });
    }
    text(path, &bytes, size > limit)
}

fn text(path: PathBuf, bytes: &[u8], is_clipped: bool) -> io::Result<Content> {
    if bytes.contains(&0) {
        return Err(io::Error::other("binary"));
    }
    Ok(Content::Text { path, text: String::from_utf8_lossy(bytes).into_owned(), is_clipped })
}

/// `path`, from the root of the repository, as it was in a commit.
pub async fn read_old(dir: &Path, hash: &str, path: &str) -> io::Result<Content> {
    let bytes = Repository::containing(dir).await?.old_file(hash, path, IMAGE_LIMIT_BYTES).await?;
    if let Some(kind) = image_kind(&bytes) {
        return Ok(Content::Image { kind, bytes });
    }
    let shown = &bytes[..bytes.len().min(TEXT_LIMIT_BYTES as usize)];
    text(path.into(), shown, shown.len() < bytes.len())
}

/// Runs a program of poppler, which not every computer has.
async fn poppler(program: &str, args: &[&str], path: &Path) -> io::Result<Vec<u8>> {
    let output = Command::new(program).args(args).arg(path).stdin(Stdio::null()).kill_on_drop(true).output();
    let output = tokio::time::timeout(PDF_TIMEOUT, output).await.map_err(|_| io::Error::other("too_slow"))?;
    let output = output.map_err(|_| io::Error::other("no_poppler"))?;
    if output.status.success() { Ok(output.stdout) } else { Err(io::Error::other("bad_pdf")) }
}

async fn pdf_pages(path: &Path) -> io::Result<u32> {
    let about = poppler("pdfinfo", &[], path).await?;
    let pages = String::from_utf8_lossy(&about).lines().find_map(|line| line.strip_prefix("Pages:")?.trim().parse().ok());
    pages.ok_or_else(|| io::Error::other("bad_pdf"))
}

/// One page of a PDF as a PNG. `path` is whole, so it never looks like an option.
pub async fn pdf_page(path: &Path, page: u32) -> io::Result<Vec<u8>> {
    let path = crate::folders::full_path(path)?;
    let page = page.to_string();
    poppler("pdftoppm", &["-png", "-r", PDF_DPI, "-f", &page, "-l", &page], &path).await
}

async fn find(dir: &Path, mentioned: &str) -> Option<PathBuf> {
    let path = match (mentioned.strip_prefix("~/"), std::env::home_dir()) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => dir.join(mentioned),
    };
    // Only regular files: reading a pipe or a device may never end.
    if path.is_file() {
        return Some(path);
    }
    let ending = mentioned.trim_start_matches("./");
    Repository::containing(dir).await.ok()?.file_ending_in(ending).await.ok()?
}

fn media_kind(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        // Photos of phones use the same container.
        [_, _, _, _, b'f', b't', b'y', b'p', brand @ ..] if ![&b"heic"[..], b"heix", b"mif1", b"avif"].iter().any(|photo| brand.starts_with(photo)) => Some("video"),
        [0x1a, 0x45, 0xdf, 0xa3, ..] => Some("video"),
        [b'I', b'D', b'3', ..] | [b'O', b'g', b'g', b'S', ..] | [b'f', b'L', b'a', b'C', ..] => Some("audio"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'A', b'V', b'E', ..] => Some("audio"),
        _ => None,
    }
}

fn image_kind(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        [b'G', b'I', b'F', b'8', ..] => Some("image/gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn opens_what_was_mentioned() {
        let dir = std::env::temp_dir().join(format!("tama-files-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src/ui")).unwrap();
        let write = |name: &str, content: &[u8]| std::fs::write(dir.join(name), content).unwrap();
        write("src/ui/a.rs", b"fn a() {}\n");
        write("data.bin", b"a\0b");
        let image = [&[0x89, b'P', b'N', b'G'][..], &vec![7; TEXT_LIMIT_BYTES as usize]].concat();
        write("shot.png", &image);

        let text = Content::Text { path: dir.join("src/ui/a.rs"), text: "fn a() {}\n".into(), is_clipped: false };
        assert_eq!(read(&dir, "src/ui/a.rs").await.unwrap(), text);
        assert_eq!(read(Path::new("/"), dir.join("src/ui/a.rs").to_str().unwrap()).await.unwrap(), text);
        assert_eq!(read(&dir, "shot.png").await.unwrap(), Content::Image { kind: "image/png", bytes: image });
        for (name, error) in [("data.bin", "binary"), ("ui/a.rs", "no_file"), ("src", "no_file")] {
            assert_eq!(read(&dir, name).await.unwrap_err().to_string(), error, "{name}");
        }
        std::process::Command::new("git").arg("-C").arg(&dir).args(["init", "--quiet"]).status().unwrap();
        let Content::Text { path, .. } = read(&dir, "ui/a.rs").await.unwrap() else { panic!("not text") };
        assert!(path.ends_with("src/ui/a.rs"));

        write("clip.mp4", b"\0\0\0\x20ftypisom");
        write("photo.heic", b"\0\0\0\x20ftypheic");
        assert_eq!(read(&dir, "clip.mp4").await.unwrap(), Content::Media { path: dir.join("clip.mp4"), kind: "video" });
        assert_eq!(read(&dir, "photo.heic").await.unwrap_err().to_string(), "binary");

        let git = |args: &[&str]| assert!(std::process::Command::new("git").arg("-C").arg(&dir).args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(args).status().unwrap().success());
        git(&["add", "src"]);
        git(&["commit", "--quiet", "--no-gpg-sign", "--no-verify", "-m", "a"]);
        write("src/ui/a.rs", b"changed");
        let hash = Repository::containing(&dir).await.unwrap().commits("", 0).await.unwrap()[0].hash.clone();
        let old = Content::Text { path: "src/ui/a.rs".into(), text: "fn a() {}\n".into(), is_clipped: false };
        assert_eq!(read_old(&dir, &hash, "src/ui/a.rs").await.unwrap(), old);
        assert_eq!(read_old(&dir, &hash, "b.rs").await.unwrap_err().to_string(), "no_file");
        assert!(read_old(&dir, "--help", "a").await.is_err());
        let tree = Repository::containing(&dir).await.unwrap().tree(&hash, "src").await.unwrap();
        assert_eq!(serde_json::json!(tree), serde_json::json!([{ "name": "ui", "is_folder": true, "size": 0 }]));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
