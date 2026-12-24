//! Types into the tmux pane a Claude Code session runs in.
//!
//! Enter approves a permission dialog and runs a command in a shell, so
//! nothing is typed unless Claude is in the foreground of that pane, and a
//! message is only written into its empty input box.

use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::time::Duration;

use tokio::process::Command;
use tokio::time::sleep;

// Claude Code treats a longer burst as pasted text, which it does not read as
// the user's own words.
const BURST_CHARS: usize = 200;
const BURST_PAUSE: Duration = Duration::from_millis(20);
const REDRAW_PAUSE: Duration = Duration::from_millis(50);
const REDRAW_ATTEMPTS: usize = 40;
// Long messages scroll inside the box: only their end is sure to be visible.
const VISIBLE_TAIL_CHARS: usize = 30;

#[derive(Debug, Clone, PartialEq)]
pub struct Terminal {
    socket: String,
    pane: String,
    claude_pid: u32,
}

#[derive(Debug, PartialEq)]
pub enum TypeError {
    /// Claude is no longer in the foreground of that pane.
    Gone,
    /// The input box is not on screen: a dialog or a menu is.
    Dialog,
    /// Typed, but the screen did not show the expected result.
    Unconfirmed,
    Invalid(&'static str),
}

impl Terminal {
    /// `tmux` and `pane` are the hook's `$TMUX` and `$TMUX_PANE`. `None` for a
    /// Claude outside tmux, or one started by a script inside someone else's pane.
    pub fn from_hook(tmux: &str, pane: &str, claude_pid: &str) -> Option<Self> {
        let socket = tmux.rsplitn(3, ',').nth(2)?;
        let is_pane = pane.strip_prefix('%').is_some_and(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()));
        let claude_pid = claude_pid.parse().ok()?;
        (is_pane && foreground_tty(claude_pid).is_some()).then(|| Terminal {
            socket: socket.into(),
            pane: pane.into(),
            claude_pid,
        })
    }

    #[cfg(test)]
    pub fn fake() -> Self {
        Terminal { socket: String::new(), pane: "%0".into(), claude_pid: u32::MAX }
    }

    pub fn is_alive(&self) -> bool {
        Path::new("/proc").join(self.claude_pid.to_string()).exists()
    }

    pub async fn screen(&self) -> Result<String, TypeError> {
        // One tmux call for both: this runs several times per second.
        let output = self
            .tmux(&["display-message", "-p", "-t", &self.pane, "#{pane_tty}", ";", "capture-pane", "-p", "-t", &self.pane])
            .await?;
        let (pane_tty, screen) = output.split_once('\n').ok_or(TypeError::Gone)?;
        self.check_tty(pane_tty)?;
        Ok(screen.trim_end().into())
    }

    pub async fn press(&self, key: &str) -> Result<(), TypeError> {
        if !is_key(key) {
            return Err(TypeError::Invalid("unknown key"));
        }
        self.check_foreground().await?;
        self.send_key(key).await
    }

    pub async fn type_text(&self, text: &str) -> Result<(), TypeError> {
        if text.chars().any(char::is_control) {
            return Err(TypeError::Invalid("control characters are not text"));
        }
        self.check_foreground().await?;
        self.send_text(text).await
    }

    pub async fn send_message(&self, message: &str) -> Result<(), TypeError> {
        let message = typeable(message)?;
        self.check_foreground().await?;
        if !self.input_box().await?.ok_or(TypeError::Dialog)?.typed.is_empty() {
            // Claude Code puts the stashed draft back after the message is sent.
            self.send_key("C-s").await?;
            self.wait_for_box(|draft| draft.is_some_and(str::is_empty)).await?;
        }
        for (index, line) in message.split('\n').enumerate() {
            if index > 0 {
                self.send_key("C-j").await?;
            }
            self.send_text(line).await?;
        }
        let tail = visible_tail(&message);
        self.wait_for_box(|typed| typed.is_some_and(|typed| typed.ends_with(&tail))).await?;
        self.send_key("Enter").await?;
        self.wait_for_box(|left| !left.is_some_and(|left| left.ends_with(&tail))).await
    }

    async fn wait_for_box(&self, is_expected: impl Fn(Option<&str>) -> bool) -> Result<(), TypeError> {
        for _ in 0..REDRAW_ATTEMPTS {
            if is_expected(self.input_box().await?.as_ref().map(|input| input.typed.as_str())) {
                return Ok(());
            }
            sleep(REDRAW_PAUSE).await;
        }
        Err(TypeError::Unconfirmed)
    }

    /// The next prompt Claude Code suggests, unless something is typed.
    pub async fn suggestion(&self) -> Result<Option<String>, TypeError> {
        self.check_foreground().await?;
        let input = self.input_box().await?;
        Ok(input.filter(|input| input.typed.is_empty() && !input.hint.is_empty()).map(|input| input.hint))
    }

    async fn input_box(&self) -> Result<Option<InputBox>, TypeError> {
        let screen = self.tmux(&["capture-pane", "-p", "-e", "-t", &self.pane]).await?;
        Ok(find_input_box(&screen))
    }

    async fn send_key(&self, key: &str) -> Result<(), TypeError> {
        self.tmux(&["send-keys", "-t", &self.pane, key]).await.map(drop)
    }

    async fn send_text(&self, text: &str) -> Result<(), TypeError> {
        let chars: Vec<char> = text.chars().collect();
        for burst in chars.chunks(BURST_CHARS) {
            let mut burst: String = burst.iter().collect();
            // tmux takes a final ";" as the end of its own command.
            if burst.ends_with(';') {
                burst.insert(burst.len() - 1, '\\');
            }
            self.tmux(&["send-keys", "-t", &self.pane, "-l", "--", &burst]).await?;
            sleep(BURST_PAUSE).await;
        }
        Ok(())
    }

    async fn check_foreground(&self) -> Result<(), TypeError> {
        let pane_tty = self.tmux(&["display-message", "-p", "-t", &self.pane, "#{pane_tty}"]).await?;
        self.check_tty(pane_tty.trim())
    }

    fn check_tty(&self, pane_tty: &str) -> Result<(), TypeError> {
        let pane_device = fs::metadata(pane_tty).map_err(|_| TypeError::Gone)?.rdev();
        if foreground_tty(self.claude_pid) == Some(pane_device) { Ok(()) } else { Err(TypeError::Gone) }
    }

    async fn tmux(&self, args: &[&str]) -> Result<String, TypeError> {
        let output = Command::new("tmux").args(["-u", "-S"]).arg(&self.socket).args(args).output().await;
        let failure = match output {
            Ok(output) if output.status.success() => return Ok(String::from_utf8_lossy(&output.stdout).into_owned()),
            Ok(output) => io::Error::other(String::from_utf8_lossy(&output.stderr).trim().to_string()),
            Err(e) => e,
        };
        eprintln!("tmux {} on {}: {failure}", args[0], self.pane);
        Err(TypeError::Gone)
    }
}

/// The device of the terminal this process is in the foreground of.
// shortcut: reads /proc, so Linux only; replace it when the hub gets a macOS build.
fn foreground_tty(pid: u32) -> Option<u64> {
    parse_foreground_tty(&fs::read_to_string(format!("/proc/{pid}/stat")).ok()?)
}

fn parse_foreground_tty(stat: &str) -> Option<u64> {
    // The process name comes in parentheses and may itself contain spaces.
    let fields: Vec<i64> =
        stat.rsplit_once(')')?.1.split_whitespace().skip(1).take(5).map_while(|field| field.parse().ok()).collect();
    let [_parent, group, _session, tty, foreground_group] = fields[..] else { return None };
    (tty != 0 && group == foreground_group).then_some(tty as u64)
}

fn is_key(key: &str) -> bool {
    const NAMED: [&str; 9] = ["Escape", "Enter", "Tab", "BTab", "BSpace", "Up", "Down", "Left", "Right"];
    NAMED.contains(&key) || matches!(key.as_bytes(), [b'C', b'-', b'a'..=b'z'])
}

fn typeable(message: &str) -> Result<String, TypeError> {
    let mut message = message.replace("\r\n", "\n").replace('\t', "    ").trim().to_string();
    if message.is_empty() {
        return Err(TypeError::Invalid("the message is empty"));
    }
    if message.chars().any(|c| c.is_control() && c != '\n') {
        return Err(TypeError::Invalid("control characters are not text"));
    }
    // Enter would pick a file suggestion after "@name", or break the line after "\".
    let has_open_mention = message.split_whitespace().next_back().is_some_and(|word| word.starts_with('@'));
    if has_open_mention || message.ends_with('\\') {
        message.push(' ');
    }
    Ok(message)
}

fn squeeze(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

fn visible_tail(message: &str) -> String {
    let squeezed: Vec<char> = squeeze(message).chars().collect();
    squeezed[squeezed.len().saturating_sub(VISIBLE_TAIL_CHARS)..].iter().collect()
}

#[derive(Debug, PartialEq)]
struct InputBox {
    /// Without whitespace, since the box wraps lines.
    typed: String,
    /// The dim text with which the box suggests a prompt.
    hint: String,
}

/// Claude Code's input box: the text between the last two rules of the screen.
/// It starts with "❯" or, in shell mode, "!", followed by a no-break space
/// (menus use a plain one).
fn find_input_box(screen: &str) -> Option<InputBox> {
    let lines: Vec<(String, String)> = screen.lines().map(split_dim).collect();
    let mut rules = lines.iter().enumerate().rev().filter(|(_, (text, _))| text.starts_with("──")).map(|(index, _)| index);
    let (bottom, top) = (rules.next()?, rules.next()?);
    let (texts, hints): (Vec<_>, Vec<_>) = lines[top + 1..bottom].iter().cloned().unzip();
    let content = texts.join("\n");
    let typed = match content.strip_prefix("❯\u{a0}") {
        Some(prompt) => squeeze(prompt),
        None if content.starts_with("!\u{a0}") => squeeze(&content),
        None => return None,
    };
    let hint = hints.join(" ").split_whitespace().collect::<Vec<_>>().join(" ");
    Some(InputBox { typed, hint })
}

/// Drops the colour codes and separates the dim text from the rest.
fn split_dim(line: &str) -> (String, String) {
    let mut parts = line.split("\x1b[");
    let mut text = parts.next().unwrap_or_default().to_string();
    let mut dim = String::new();
    let mut is_dim = false;
    for part in parts {
        let Some((codes, rest)) = part.split_once('m') else { continue };
        match codes {
            "2" => is_dim = true,
            "0" | "" | "22" => is_dim = false,
            _ => {}
        }
        if is_dim { &mut dim } else { &mut text }.push_str(rest);
    }
    (text, dim)
}

#[cfg(test)]
#[path = "tmux_tests.rs"]
mod tests;
