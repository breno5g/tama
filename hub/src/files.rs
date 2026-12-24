//! Opens a file that Claude mentioned.

use std::io;
use std::path::{Path, PathBuf};

use tokio::fs::File;
use tokio::io::AsyncReadExt;

use crate::git::Repository;

const TEXT_LIMIT_BYTES: u64 = 512 * 1024;
const IMAGE_LIMIT_BYTES: u64 = 20 * 1024 * 1024;

#[derive(Debug, PartialEq)]
pub enum Content {
    Text { path: PathBuf, text: String, is_clipped: bool },
    Image { kind: &'static str, bytes: Vec<u8> },
}

/// `mentioned` as Claude wrote it: absolute, from `~`, from `dir`, or only the
/// end of the path of a file in the repository.
pub async fn read(dir: &Path, mentioned: &str) -> io::Result<Content> {
    let path = find(dir, mentioned).await.ok_or_else(|| io::Error::other("no_file"))?;
    let file = File::open(&path).await?;
    let size = file.metadata().await?.len();
    let mut bytes = Vec::new();
    let mut reader = file.take(TEXT_LIMIT_BYTES);
    reader.read_to_end(&mut bytes).await?;
    if let Some(kind) = image_kind(&bytes) {
        if size > IMAGE_LIMIT_BYTES {
            return Err(io::Error::other("too_big"));
        }
        reader.set_limit(IMAGE_LIMIT_BYTES);
        reader.read_to_end(&mut bytes).await?;
        return Ok(Content::Image { kind, bytes });
    }
    if bytes.contains(&0) {
        return Err(io::Error::other("binary"));
    }
    let text = String::from_utf8_lossy(&bytes).into_owned();
    Ok(Content::Text { path, text, is_clipped: size > TEXT_LIMIT_BYTES })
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
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
