//! `tama-hub <folder>`: the tmux session of a project, opened or taken up again.

use std::io;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;

fn tmux(args: &[&str]) -> Option<String> {
    let output = Command::new("tmux").args(args).output().ok().filter(|output| output.status.success())?;
    Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// tmux takes "." and ":" as separators.
fn plain(name: &str) -> String {
    name.replace(['.', ':'], "_")
}

/// The folder's name, with its parent's when another project already took that one.
fn session_name(folder: &Path, path_of: impl Fn(&str) -> Option<String>) -> String {
    let part = |path: Option<&Path>| path.and_then(Path::file_name).map(|name| plain(&name.to_string_lossy()));
    let name = part(Some(folder)).unwrap_or_else(|| "raiz".into());
    let is_taken = path_of(&name).is_some_and(|path| Path::new(&path) != folder);
    if is_taken { format!("{name}-{}", part(folder.parent()).unwrap_or_default()) } else { name }
}

/// Only returns when it fails: tmux takes the place of this program.
pub fn open(folder: &str) -> io::Result<()> {
    let folder = Path::new(folder).canonicalize()?;
    let name = session_name(&folder, |name| tmux(&["display-message", "-p", "-t", &format!("={name}:"), "#{session_path}"]));
    let place = folder.to_str().ok_or_else(|| io::Error::other("the path is not UTF-8"))?;
    if std::env::var_os("TMUX").is_none() {
        return Err(Command::new("tmux").args(["new-session", "-A", "-s", &name, "-c", place]).exec());
    }
    let target = format!("={name}");
    if tmux(&["has-session", "-t", &target]).is_none() {
        tmux(&["new-session", "-d", "-s", &name, "-c", place]).ok_or_else(|| io::Error::other("tmux did not open it"))?;
    }
    Err(Command::new("tmux").args(["switch-client", "-t", &target]).exec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_session_after_the_folder() {
        let taken = |name: &str| (name == "app").then(|| "/other/app".to_string());
        assert_eq!(session_name(Path::new("/work/my.site"), taken), "my_site");
        assert_eq!(session_name(Path::new("/work/app"), taken), "app-work");
        assert_eq!(session_name(Path::new("/other/app"), taken), "app");
    }
}
