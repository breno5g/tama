//! Looking around this computer's folders, and moving files to and from the phone.

use std::io;
use std::path::{Component, Path, PathBuf};
use std::process::Stdio;
use std::time::UNIX_EPOCH;

use axum::body::{Body, Bytes};
use serde::Serialize;
use tokio::fs::File;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio::process::Command;
use tokio::sync::mpsc;
use tokio_stream::StreamExt;
use tokio_stream::wrappers::ReceiverStream;

const CHUNK_BYTES: usize = 64 * 1024;

#[derive(Debug, Serialize)]
pub struct Folder {
    path: PathBuf,
    parent: Option<PathBuf>,
    entries: Vec<Entry>,
}

#[derive(Debug, Serialize)]
struct Entry {
    name: String,
    is_folder: bool,
    size: u64,
    modified_at: u64,
}

fn failure(code: &'static str) -> io::Error {
    io::Error::other(code)
}

/// Reads "~" at the start. Only whole paths: there is no current folder to start from.
pub fn full_path(path: &Path) -> io::Result<PathBuf> {
    let path = match (path.strip_prefix("~"), std::env::home_dir()) {
        (Ok(rest), Some(home)) => home.join(rest),
        _ => path.into(),
    };
    if path.is_absolute() { Ok(path) } else { Err(failure("no_file")) }
}

/// Folders first, each kind by name.
pub fn list(path: &Path) -> io::Result<Folder> {
    let path = full_path(path)?.canonicalize().map_err(|_| failure("no_folder"))?;
    let mut entries: Vec<Entry> = std::fs::read_dir(&path)?
        .flatten()
        .map(|entry| {
            // Follows links; a broken one is shown as an empty file.
            let about = std::fs::metadata(entry.path()).ok();
            let modified_at = about.as_ref().and_then(|about| about.modified().ok()?.duration_since(UNIX_EPOCH).ok());
            Entry {
                name: entry.file_name().to_string_lossy().into_owned(),
                is_folder: about.as_ref().is_some_and(|about| about.is_dir()),
                size: about.as_ref().map_or(0, |about| about.len()),
                modified_at: modified_at.map_or(0, |at| at.as_secs()),
            }
        })
        .collect();
    entries.sort_by_cached_key(|entry| (!entry.is_folder, entry.name.to_lowercase()));
    Ok(Folder { parent: path.parent().map(Path::to_path_buf), path, entries })
}

/// One name, that stays in its folder.
fn is_name(name: &str) -> bool {
    let mut parts = Path::new(name).components();
    matches!((parts.next(), parts.next()), (Some(Component::Normal(only)), None) if only == name)
        && !name.chars().any(char::is_control)
}

fn free_place(folder: &Path, name: &str) -> io::Result<PathBuf> {
    if !is_name(name) {
        return Err(failure("bad_name"));
    }
    let place = folder.join(name);
    // A broken link is there too.
    if place.symlink_metadata().is_ok() { Err(failure("exists")) } else { Ok(place) }
}

/// Never over another file.
pub fn rename(path: &Path, name: &str) -> io::Result<()> {
    let path = full_path(path)?;
    let folder = path.parent().ok_or_else(|| failure("no_file"))?;
    std::fs::rename(&path, free_place(folder, name)?)
}

/// The real place of what may go to the trash: never the home folder, nor one that has it inside.
fn disposable(path: &Path, home: &Path) -> io::Result<PathBuf> {
    let home = home.canonicalize()?;
    let path = full_path(path)?;
    // Without ".." or a link on the way, so that what is refused below stays refused.
    let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else { return Err(failure("no_file")) };
    let path = folder.canonicalize().map_err(|_| failure("no_file"))?.join(name);
    path.symlink_metadata().map_err(|_| failure("no_file"))?;
    if home.starts_with(&path) { Err(failure("not_this_folder")) } else { Ok(path) }
}

/// To the trash of the desktop, from where it can come back.
pub async fn trash(path: &Path) -> io::Result<()> {
    let home = std::env::home_dir().ok_or_else(|| failure("no_trash"))?;
    let path = disposable(path, &home)?;
    let moving = Command::new("gio").arg("trash").arg("--").arg(&path).stdin(Stdio::null()).output();
    let output = moving.await.map_err(|_| failure("no_trash"))?;
    if output.status.success() {
        return Ok(());
    }
    eprintln!("trash {}: {}", path.display(), String::from_utf8_lossy(&output.stderr).trim());
    Err(failure("no_trash"))
}

/// A file being received. What did not arrive whole does not stay.
struct Partial(Option<PathBuf>);

impl Drop for Partial {
    fn drop(&mut self) {
        if let Some(path) = &self.0
            && let Err(e) = std::fs::remove_file(path)
        {
            eprintln!("partial upload {}: {e}", path.display());
        }
    }
}

/// Writes a new file; never over another one.
pub async fn receive(folder: &Path, name: &str, content: Body) -> io::Result<PathBuf> {
    let folder = full_path(folder)?;
    free_place(&folder, name)?;
    let staged = folder.join(format!(".{}.tama-part", crate::random_hex(4)));
    let mut file = File::create_new(&staged).await?;
    let mut partial = Partial(Some(staged.clone()));
    let mut content = content.into_data_stream();
    while let Some(chunk) = content.next().await {
        file.write_all(&chunk.map_err(io::Error::other)?).await?;
    }
    file.flush().await?;
    // Asked again: something may have taken the name meanwhile.
    let place = free_place(&folder, name)?;
    tokio::fs::rename(&staged, &place).await?;
    partial.0 = None;
    Ok(place)
}

/// What to send to the phone, and its name there: the file, or the folder as a zip.
pub async fn send(path: &Path) -> io::Result<(String, Body)> {
    let about = tokio::fs::metadata(path).await.map_err(|_| failure("no_file"))?;
    let name = path.file_name().ok_or_else(|| failure("no_file"))?.to_string_lossy().into_owned();
    if about.is_file() {
        let file = File::open(path).await?;
        return Ok((name, stream(|sender| async move { pump(file, &sender).await.map(drop) })));
    }
    // Only files and folders: reading a pipe or a device may never end.
    if !about.is_dir() {
        return Err(failure("no_file"));
    }
    let folder = path.parent().ok_or_else(|| failure("no_file"))?;
    let mut zip = Command::new("zip")
        // Links stay links: what they point to may be anywhere.
        .args(["-q", "-r", "-y", "-"])
        // A name may start with "-".
        .arg(format!("./{name}"))
        .current_dir(folder)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| failure("no_zip"))?;
    let output = zip.stdout.take().expect("stdout is piped");
    let body = stream(|sender| async move {
        let is_whole = pump(output, &sender).await?;
        // An error here cuts the download, so that half a zip does not look finished.
        if is_whole && !zip.wait().await?.success() {
            return Err(io::Error::other("zip failed"));
        }
        Ok(())
    });
    Ok((format!("{name}.zip"), body))
}

/// The size of a regular file, and `None` for anything else.
pub async fn file_size(path: &Path) -> Option<u64> {
    tokio::fs::metadata(path).await.ok().filter(|about| about.is_file()).map(|about| about.len())
}

/// `length` bytes of a file, from `start`.
pub async fn part(path: &Path, start: u64, length: u64) -> io::Result<Body> {
    let mut file = File::open(path).await?;
    file.seek(io::SeekFrom::Start(start)).await?;
    Ok(stream(|sender| async move { pump(file.take(length), &sender).await.map(drop) }))
}

type Chunks = mpsc::Sender<io::Result<Bytes>>;

fn stream<F: Future<Output = io::Result<()>> + Send + 'static>(fill: impl FnOnce(Chunks) -> F) -> Body {
    let (sender, receiver) = mpsc::channel(4);
    let filling = fill(sender.clone());
    tokio::spawn(async move {
        if let Err(e) = filling.await {
            eprintln!("download: {e}");
            // Nobody listens if the phone went away.
            let _ = sender.send(Err(e)).await;
        }
    });
    Body::from_stream(ReceiverStream::new(receiver))
}

/// Returns whether all of it was sent: the phone may go away.
async fn pump(mut source: impl AsyncRead + Unpin, sender: &Chunks) -> io::Result<bool> {
    loop {
        let mut chunk = Vec::with_capacity(CHUNK_BYTES);
        if source.read_buf(&mut chunk).await? == 0 {
            return Ok(true);
        }
        if sender.send(Ok(chunk.into())).await.is_err() {
            return Ok(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_only_names_that_stay_in_the_folder() {
        assert!(["a.txt", "-x", ".env", "ação 1"].into_iter().all(is_name));
        assert!(!["", ".", "..", "a/b", "/a", "a/", "../a", "a\nb"].into_iter().any(is_name));
    }

    #[tokio::test]
    async fn lists_receives_renames_and_sends() {
        let dir = std::env::temp_dir().join(format!("tama-folders-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Sub")).unwrap();
        let dir = dir.canonicalize().unwrap();
        let names = || list(&dir).unwrap().entries.into_iter().map(|entry| entry.name).collect::<Vec<_>>();

        receive(&dir, "b.txt", Body::from("hello")).await.unwrap();
        let taken = receive(&dir, "b.txt", Body::from("other")).await.unwrap_err();
        assert_eq!(taken.to_string(), "exists");
        assert_eq!(std::fs::read_to_string(dir.join("b.txt")).unwrap(), "hello");
        let cut = Body::from_stream(tokio_stream::iter([Ok(Bytes::from("half")), Err(io::Error::other("gone"))]));
        assert!(receive(&dir, "cut.txt", cut).await.is_err());
        assert_eq!(names(), ["Sub", "b.txt"], "nothing is left of what was cut");

        std::fs::write(dir.join("c"), "").unwrap();
        assert_eq!(rename(&dir.join("b.txt"), "c").unwrap_err().to_string(), "exists");
        rename(&dir.join("b.txt"), "A.txt").unwrap();
        assert_eq!(names(), ["Sub", "A.txt", "c"]);

        // Only asks what may go: a test never deletes.
        let home = dir.join("Sub");
        for (path, error) in [(home.clone(), "not_this_folder"), (dir.clone(), "not_this_folder"), (home.join("../../"), "no_file"), (dir.join("none"), "no_file"), ("/".into(), "no_file")] {
            assert_eq!(disposable(&path, &home).unwrap_err().to_string(), error, "{}", path.display());
        }
        assert_eq!(disposable(&home.join("../A.txt"), &home).unwrap(), dir.join("A.txt"));

        let (name, body) = send(&dir.join("A.txt")).await.unwrap();
        assert_eq!((name.as_str(), &axum::body::to_bytes(body, 100).await.unwrap()[..]), ("A.txt", &b"hello"[..]));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
