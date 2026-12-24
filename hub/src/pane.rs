//! Any pane of the user's tmux, whatever runs in it, and opening new ones.

use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use tokio::time::sleep;

use crate::screen::{self, Screen};

// Claude Code treats a longer burst as pasted text, which it does not read as
// the user's own words.
const BURST_CHARS: usize = 200;
const BURST_PAUSE: Duration = Duration::from_millis(20);
const PASTE_BUFFER: &str = "tama-paste";
const MAX_NAME_CHARS: usize = 60;
const NEW_SESSION_SIZE: (u32, u32) = (120, 40);
// The shell can tell that the phone opened it.
const FROM_PHONE: [&str; 2] = ["-e", "TAMA_CLIENT=phone"];
const FIELDS: &str = "#{pane_id}\t#{session_name}\t#{window_index}\t#{window_name}\t#{pane_current_command}\t#{pane_current_path}\t#{session_attached}\t#{pane_active}\t#{window_activity}\t#{pane_left},#{pane_top},#{pane_width},#{pane_height},#{window_width},#{window_height}\t#{window_id}";
const PEEK_LINES: usize = 8;
const COPIED_BYTES: usize = 100_000;

#[derive(Debug, PartialEq)]
pub enum TypeError {
    /// The pane is closed, or Claude is no longer in its foreground.
    Gone,
    /// The input box is not on screen: a dialog or a menu is.
    Dialog,
    /// Typed, but the screen did not show the expected result.
    Unconfirmed,
    Invalid(&'static str),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pane {
    socket: String,
    id: String,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct PaneView {
    /// Without the "%" tmux writes before it.
    pub id: u32,
    pub session: String,
    pub window: u32,
    /// Stays the same when the window moves or is renamed.
    pub window_id: u32,
    pub window_name: String,
    pub command: String,
    pub cwd: String,
    /// Someone has this tmux session open on the computer.
    pub is_attached: bool,
    /// The pane in use in its window.
    pub is_active: bool,
    /// When its window last showed something new, to the minute: the list is sent again when it changes.
    pub active_at: u64,
    /// Left, top, width and height, and the width and height of its window.
    pub place: [u32; 6],
    /// The Claude Code session running in it.
    pub claude: Option<String>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Program {
    Claude,
    Continue,
    Shell,
}

/// A change to where a pane is, or to the window and session it is in.
#[derive(Debug, Deserialize)]
#[serde(tag = "change", rename_all = "snake_case")]
pub enum Arrange {
    RenameWindow { name: String },
    RenameSession { name: String },
    /// Trades places with the window of another pane.
    SwapWindow { with: u32 },
    /// Into the window of another pane.
    Join { to: u32 },
    /// Into a window of its own.
    Break,
    Split,
    SplitBeside,
    NewWindow,
    Zoom,
    CloseWindow,
    CloseSession,
}

impl Program {
    fn command(self) -> Option<&'static str> {
        match self {
            Program::Claude => Some("claude"),
            Program::Continue => Some("claude --continue"),
            Program::Shell => None,
        }
    }
}

impl Pane {
    /// `id` as tmux writes it, like "%7".
    pub fn new(socket: &str, id: &str) -> Option<Self> {
        id.strip_prefix('%')?.parse::<u32>().ok()?;
        Some(Pane { socket: socket.into(), id: id.into() })
    }

    /// From the `$TMUX` and `$TMUX_PANE` of what runs in it.
    pub fn from_env(tmux: &str, pane: &str) -> Option<Self> {
        Pane::new(tmux.rsplitn(3, ',').nth(2)?, pane)
    }

    pub fn of_user(id: u32) -> Self {
        Pane { socket: user_socket(), id: format!("%{id}") }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn socket(&self) -> &str {
        &self.socket
    }

    /// The tty of the pane and what is on its screen.
    pub async fn capture(&self) -> Result<(String, Screen), TypeError> {
        // One tmux call for both: this runs several times per second.
        let output = self
            .tmux(&["display-message", "-p", "-t", &self.id, screen::FIELDS, ";", "capture-pane", "-p", "-e", "-t", &self.id])
            .await?;
        Screen::parse(&output).ok_or(TypeError::Gone)
    }

    /// The value of a tmux format, such as "#{pane_tty}".
    pub async fn show(&self, format: &str) -> Result<String, TypeError> {
        Ok(self.tmux(&["display-message", "-p", "-t", &self.id, format]).await?.trim().into())
    }

    pub async fn press(&self, key: &str) -> Result<(), TypeError> {
        if !is_key(key) {
            return Err(TypeError::Invalid("unknown key"));
        }
        self.tmux(&["send-keys", "-t", &self.id, key]).await.map(drop)
    }

    pub async fn type_text(&self, text: &str) -> Result<(), TypeError> {
        if text.chars().any(char::is_control) {
            return Err(TypeError::Invalid("control characters are not text"));
        }
        let chars: Vec<char> = text.chars().collect();
        for burst in chars.chunks(BURST_CHARS) {
            let mut burst: String = burst.iter().collect();
            // tmux takes a final ";" as the end of its own command.
            if burst.ends_with(';') {
                burst.insert(burst.len() - 1, '\\');
            }
            self.tmux(&["send-keys", "-t", &self.id, "-l", "--", &burst]).await?;
            sleep(BURST_PAUSE).await;
        }
        Ok(())
    }

    /// Typed into the shell, so the user's own PATH and aliases apply, and the shell stays when it ends.
    pub async fn run(&self, command: &str) -> io::Result<()> {
        let typing = async {
            self.type_text(command).await?;
            self.press("Enter").await
        };
        typing.await.map_err(|_| io::Error::other("the new pane closed at once"))
    }

    /// Pasted whole, so that programs do not take each line as an Enter.
    pub async fn paste(&self, text: &str) -> Result<(), TypeError> {
        // An escape code could end the paste and type the rest.
        if text.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\t')) {
            return Err(TypeError::Invalid("control characters are not text"));
        }
        let mut load = Command::new("tmux").args(["-S", &self.socket, "load-buffer", "-b", PASTE_BUFFER, "-"])
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|_| TypeError::Gone)?;
        let mut stdin = load.stdin.take().expect("stdin is piped");
        let written = stdin.write_all(text.as_bytes()).await;
        drop(stdin);
        let is_loaded = load.wait().await.is_ok_and(|status| status.success());
        if written.is_err() || !is_loaded {
            return Err(TypeError::Gone);
        }
        self.tmux(&["paste-buffer", "-p", "-d", "-b", PASTE_BUFFER, "-t", &self.id]).await.map(drop)
    }

    pub async fn arrange(&self, change: Arrange) -> Result<(), TypeError> {
        let id = self.id.as_str();
        let other = |pane: u32| format!("%{pane}");
        let done = match change {
            Arrange::RenameWindow { name } => self.tmux(&["rename-window", "-t", id, "--", &literal(&name)?]).await,
            Arrange::RenameSession { name } => self.tmux(&["rename-session", "-t", id, "--", &literal(&name)?]).await,
            Arrange::SwapWindow { with } => self.tmux(&["swap-window", "-d", "-s", id, "-t", &other(with)]).await,
            Arrange::Join { to } => self.tmux(&["join-pane", "-d", "-s", id, "-t", &other(to)]).await,
            Arrange::Break => self.tmux(&["break-pane", "-d", "-s", id]).await,
            Arrange::Split => self.tmux(&["split-window", "-d", "-t", id, "-c", "#{pane_current_path}"]).await,
            Arrange::SplitBeside => self.tmux(&["split-window", "-d", "-h", "-t", id, "-c", "#{pane_current_path}"]).await,
            Arrange::NewWindow => self.tmux(&["new-window", "-d", "-a", "-t", id, "-c", "#{pane_current_path}"]).await,
            Arrange::Zoom => self.tmux(&["resize-pane", "-Z", "-t", id]).await,
            Arrange::CloseWindow => self.tmux(&["kill-window", "-t", id]).await,
            Arrange::CloseSession => self.tmux(&["kill-session", "-t", id]).await,
        };
        done.map(drop)
    }

    /// The last lines with something on them, without colours.
    pub async fn peek(&self) -> Result<String, TypeError> {
        let screen = self.tmux(&["capture-pane", "-p", "-t", &self.id]).await?;
        let lines: Vec<&str> = screen.lines().map(str::trim_end).filter(|line| !line.is_empty()).collect();
        Ok(lines[lines.len().saturating_sub(PEEK_LINES)..].join("\n"))
    }

    pub async fn close(&self) -> Result<(), TypeError> {
        self.tmux(&["kill-pane", "-t", &self.id]).await.map(drop)
    }

    pub async fn tmux(&self, args: &[&str]) -> Result<String, TypeError> {
        run(Command::new("tmux").args(["-u", "-S", &self.socket]).args(args)).await.map_err(|failure| {
            eprintln!("tmux {} on {}: {failure}", args[0], self.id);
            TypeError::Gone
        })
    }
}

/// Every pane of the user's tmux; empty when it is not running. `claude_in`
/// tells which Claude Code session runs in a pane.
pub async fn list(claude_in: impl Fn(&Pane) -> Option<String>) -> Vec<PaneView> {
    let socket = user_socket();
    let output = run(Command::new("tmux").args(["-u", "-S", &socket, "list-panes", "-a", "-F", FIELDS])).await;
    let panes = output.unwrap_or_default();
    panes.lines().filter_map(|line| parse_pane(line, |id| claude_in(&Pane { socket: socket.clone(), id: id.into() }))).collect()
}

fn parse_pane(line: &str, claude_in: impl Fn(&str) -> Option<String>) -> Option<PaneView> {
    let [id, session, window, window_name, command, cwd, attached, active, active_at, place, window_id] = line.split('\t').collect::<Vec<_>>()[..] else {
        return None;
    };
    Some(PaneView {
        id: id.strip_prefix('%')?.parse().ok()?,
        session: session.into(),
        window: window.parse().ok()?,
        window_id: window_id.strip_prefix('@')?.parse().ok()?,
        window_name: window_name.into(),
        command: command.into(),
        cwd: cwd.into(),
        is_attached: attached != "0",
        is_active: active == "1",
        active_at: active_at.parse::<u64>().ok()? / 60 * 60,
        place: place.split(',').map(|cells| cells.parse().ok()).collect::<Option<Vec<_>>>()?.try_into().ok()?,
        claude: claude_in(id),
    })
}

/// What was copied in tmux, latest first: when, and the name of its buffer.
pub async fn copies() -> Vec<(u64, String)> {
    let listing = run(Command::new("tmux").args(["-u", "-S", &user_socket(), "list-buffers", "-F", "#{buffer_created}\t#{buffer_name}"])).await;
    let read = |line: &str| line.split_once('\t').and_then(|(at, name)| Some((at.parse().ok()?, name.to_string())));
    listing.unwrap_or_default().lines().filter_map(read).filter(|(_, name)| name != PASTE_BUFFER).collect()
}

/// `None` when it is gone, or too long for a phone.
pub async fn copied(name: &str) -> Option<String> {
    let text = run(Command::new("tmux").args(["-u", "-S", &user_socket(), "show-buffer", "-b", name])).await.ok()?;
    (text.len() <= COPIED_BYTES).then_some(text)
}

/// A name that tmux takes as it is: it would expand "#" and end the command at a final ";".
pub fn literal(name: &str) -> Result<String, TypeError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME_CHARS || name.chars().any(char::is_control) {
        return Err(TypeError::Invalid("not a name"));
    }
    let name = name.replace('#', "##");
    Ok(name.strip_suffix(';').map_or(name.clone(), |start| format!("{start}\\;")))
}

/// Opens a window in the background, in `session` or in the latest one, and starts `program` in it.
/// A session that does not exist is created.
pub async fn open(cwd: &Path, program: Program, session: Option<&str>) -> io::Result<u32> {
    let new_name = session.map(literal).transpose().map_err(|_| io::Error::other("not a session name"))?;
    let existing = match session {
        Some(name) => session_id(name.trim()).await,
        None => None,
    };
    let is_new = session.is_some() && existing.is_none();
    let place = ["-d", "-P", "-F", "#{pane_id}", FROM_PHONE[0], FROM_PHONE[1], "-c"];
    let target = existing.iter().flat_map(|id| ["-t".to_string(), format!("{id}:")]);
    let mut new_window = Command::new("tmux");
    new_window.args(["-u", "-S", &user_socket(), "new-window"]).args(place).arg(cwd).args(target);
    let window = if is_new { None } else { run(&mut new_window).await.ok() };
    let id = match window {
        Some(id) => id,
        // tmux, or that session, is not running.
        None => start_session(new_name.as_deref(), NEW_SESSION_SIZE, cwd, &FROM_PHONE).await?,
    };
    let pane = Pane::new(&user_socket(), id.trim()).ok_or_else(|| io::Error::other("tmux did not say which pane it opened"))?;
    if let Some(command) = program.command() {
        pane.run(command).await?;
    }
    id.trim().trim_start_matches('%').parse().map_err(io::Error::other)
}

/// In the background, and in a scope of its own: it outlives the hub's service. Returns its pane.
async fn start_session(name: Option<&str>, (width, height): (u32, u32), cwd: &Path, extra: &[&str]) -> io::Result<String> {
    let mut tmux = Command::new("systemd-run");
    tmux.args(["--user", "--scope", "--quiet", "--collect", "tmux", "-u", "-L", "default", "new-session", "-d", "-P", "-F", "#{pane_id}"]);
    tmux.args(name.iter().flat_map(|name| ["-s", name]));
    tmux.args(["-x", &width.to_string(), "-y", &height.to_string()]).args(extra).arg("-c").arg(cwd).env_remove("TMUX");
    Ok(run(&mut tmux).await?.trim().into())
}

/// Like `start_session`, with a name as the user wrote it.
pub async fn new_session(name: Option<&str>, size: (u32, u32), cwd: &Path) -> io::Result<String> {
    let name = name.map(literal).transpose().map_err(|_| io::Error::other("not a session name"))?;
    start_session(name.as_deref(), size, cwd, &[]).await
}

/// A command to the user's own tmux server.
pub async fn user_tmux(args: &[&str]) -> io::Result<String> {
    run(Command::new("tmux").args(["-u", "-S", &user_socket()]).args(args)).await
}

/// How tmux names a session in commands: its own name may have characters that mean something else there.
async fn session_id(name: &str) -> Option<String> {
    let sessions = run(Command::new("tmux").args(["-u", "-S", &user_socket(), "list-sessions", "-F", "#{session_id}\t#{session_name}"])).await;
    sessions.ok()?.lines().find_map(|line| line.split_once('\t').filter(|(_, each)| *each == name).map(|(id, _)| id.into()))
}

/// Where Claude Code has been used, the latest first.
pub fn projects() -> io::Result<Vec<PathBuf>> {
    let home = std::env::home_dir().ok_or_else(|| io::Error::other("no home directory"))?;
    let config: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(home.join(".claude.json"))?)?;
    let known = config["projects"].as_object().map(|projects| projects.keys().map(PathBuf::from).collect::<Vec<_>>());
    let used_at = |project: &Path| {
        let folder: String = project.to_string_lossy().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
        std::fs::metadata(home.join(".claude/projects").join(folder)).and_then(|folder| folder.modified()).ok()
    };
    let mut projects = known.unwrap_or_default();
    projects.retain(|project| !project.starts_with("/tmp") && project.is_dir());
    projects.sort_by_cached_key(|project| std::cmp::Reverse(used_at(project)));
    Ok(projects)
}

/// The server that a plain `tmux` uses.
pub fn user_socket() -> String {
    let dir = std::env::var("TMUX_TMPDIR").unwrap_or_else(|_| "/tmp".into());
    let uid = std::fs::metadata("/proc/self").map_or(0, |process| process.uid());
    format!("{dir}/tmux-{uid}/default")
}

async fn run(command: &mut Command) -> io::Result<String> {
    let output = command.output().await?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    Err(io::Error::other(String::from_utf8_lossy(&output.stderr).trim().to_string()))
}

/// A key as tmux names it, with its modifiers in this order: "C-M-S-Up", "M-x".
fn is_key(key: &str) -> bool {
    const NAMED: [&str; 27] = [
        "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12",
        "Escape", "Enter", "Tab", "BTab", "BSpace", "Up", "Down", "Left", "Right", "PPage", "NPage", "Home", "End", "DC", "Space",
    ];
    let name = ["C-", "M-", "S-"].iter().fold(key, |rest, modifier| rest.strip_prefix(modifier).unwrap_or(rest));
    let is_modified = name.len() < key.len();
    // tmux takes a ";" as the end of its own command.
    let is_character = matches!(name.as_bytes(), [byte] if byte.is_ascii_graphic() && *byte != b';');
    NAMED.contains(&name) || (is_modified && is_character)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_known_keys() {
        assert!(["Escape", "C-c", "Up", "C-M-S-Left", "M-x", "PPage"].into_iter().all(is_key));
        assert!(!["C-", "C-bb", "M-C-a", "C-;", "a", "kill-server", "-X", ""].into_iter().any(is_key));
    }

    #[test]
    fn passes_names_to_tmux_as_they_are() {
        assert_eq!(literal(" a #(b); c; ").unwrap(), "a ##(b); c\\;");
        assert!(["", "  ", "a\nb"].into_iter().all(|name| literal(name).is_err()));
    }

    #[test]
    fn accepts_only_pane_ids() {
        assert!(Pane::new("/s", "%7").is_some());
        assert!(["7", "%", "%7; kill-server", "main"].iter().all(|id| Pane::new("/s", id).is_none()));
    }

    #[test]
    fn reads_the_list_of_panes() {
        let pane = parse_pane("%7\twork\t2\tmy tests\tzsh\t/work/a b\t1\t1\t125\t0,1,80,24,80,50\t@4", |id| (id == "%7").then(|| "s1".into())).unwrap();
        assert_eq!((pane.id, pane.session.as_str(), pane.window, pane.window_name.as_str()), (7, "work", 2, "my tests"));
        assert_eq!((pane.command.as_str(), pane.cwd.as_str(), pane.is_attached), ("zsh", "/work/a b", true));
        assert_eq!(pane.window_id, 4);
        assert_eq!((pane.is_active, pane.active_at), (true, 120));
        assert_eq!((pane.claude.as_deref(), pane.place), (Some("s1"), [0, 1, 80, 24, 80, 50]));
        assert_eq!(parse_pane("no server running", |_| None), None);
    }
}
