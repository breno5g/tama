//! Types into the tmux pane a Claude Code session runs in.
//!
//! Enter approves a permission dialog and runs a command in a shell, so
//! nothing is typed unless Claude is in the foreground of that pane, and a
//! message is only written into its empty input box.

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::time::Duration;

use tokio::time::sleep;

use crate::pane::{Pane, TypeError};
use crate::screen::{self, Fit, Fitted, History, Screen};

const REDRAW_PAUSE: Duration = Duration::from_millis(50);
const REDRAW_ATTEMPTS: usize = 40;
// Long messages scroll inside the box: only their end is sure to be visible.
const VISIBLE_TAIL_CHARS: usize = 30;

#[derive(Debug, Clone, PartialEq)]
pub struct Terminal {
    pane: Pane,
    claude_pid: u32,
}

impl Terminal {
    /// `tmux` and `pane` are the hook's `$TMUX` and `$TMUX_PANE`. `None` for a
    /// Claude outside tmux, or one started by a script inside someone else's pane.
    pub fn from_hook(tmux: &str, pane: &str, claude_pid: &str) -> Option<Self> {
        let socket = tmux.rsplitn(3, ',').nth(2)?;
        let pane = Pane::new(socket, pane)?;
        let claude_pid = claude_pid.parse().ok()?;
        foreground_tty(claude_pid).is_some().then_some(Terminal { pane, claude_pid })
    }

    #[cfg(test)]
    pub fn fake() -> Self {
        Terminal { pane: Pane::of_user(0), claude_pid: u32::MAX }
    }

    pub fn is_alive(&self) -> bool {
        Path::new("/proc").join(self.claude_pid.to_string()).exists()
    }

    pub async fn screen(&self) -> Result<Screen, TypeError> {
        let (tty, screen) = self.pane.capture().await?;
        self.check_tty(&tty)?;
        Ok(screen)
    }

    pub async fn history(&self, from: Option<u64>) -> Result<History, TypeError> {
        self.check_foreground().await?;
        screen::history(&self.pane, from).await
    }

    pub async fn fit(&self, size: Fit) -> Result<Fitted, TypeError> {
        self.check_foreground().await?;
        Fitted::new(self.pane.clone(), size).await
    }

    pub async fn press(&self, key: &str) -> Result<(), TypeError> {
        self.check_foreground().await?;
        self.pane.press(key).await
    }

    pub async fn type_text(&self, text: &str) -> Result<(), TypeError> {
        self.check_foreground().await?;
        self.pane.type_text(text).await
    }

    pub async fn paste(&self, text: &str) -> Result<(), TypeError> {
        self.check_foreground().await?;
        self.pane.paste(text).await
    }

    pub fn pane(&self) -> &Pane {
        &self.pane
    }

    pub async fn send_message(&self, message: &str) -> Result<(), TypeError> {
        let message = typeable(message)?;
        self.check_foreground().await?;
        if !self.input_box().await?.ok_or(TypeError::Dialog)?.typed.is_empty() {
            // Claude Code puts the stashed draft back after the message is sent.
            self.pane.press("C-s").await?;
            self.wait_for_box(|draft| draft.is_some_and(str::is_empty)).await?;
        }
        for (index, line) in message.split('\n').enumerate() {
            if index > 0 {
                self.pane.press("C-j").await?;
            }
            self.pane.type_text(line).await?;
        }
        let tail = visible_tail(&message);
        self.wait_for_box(|typed| typed.is_some_and(|typed| typed.ends_with(&tail))).await?;
        self.pane.press("Enter").await?;
        self.wait_for_box(|left| !left.is_some_and(|left| left.ends_with(&tail))).await
    }

    /// What is in the input box, without whitespace; `None` when a dialog or a menu is on screen.
    pub async fn typed(&self) -> Result<Option<String>, TypeError> {
        self.check_foreground().await?;
        Ok(self.input_box().await?.map(|input| input.typed))
    }

    pub async fn wait_for_box(&self, is_expected: impl Fn(Option<&str>) -> bool) -> Result<(), TypeError> {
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
        let (_, screen) = self.pane.capture().await?;
        Ok(find_input_box(screen.lines(), screen.cursor_line()))
    }

    async fn check_foreground(&self) -> Result<(), TypeError> {
        self.check_tty(&self.pane.show("#{pane_tty}").await?)
    }

    fn check_tty(&self, pane_tty: &str) -> Result<(), TypeError> {
        let pane_device = fs::metadata(pane_tty).map_err(|_| TypeError::Gone)?.rdev();
        if foreground_tty(self.claude_pid) == Some(pane_device) { Ok(()) } else { Err(TypeError::Gone) }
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

pub fn squeeze(text: &str) -> String {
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

/// Claude Code's input box: the text between two rules of the screen, around
/// the cursor or, if it is elsewhere, at the bottom. A resized terminal may
/// still show an old copy of the box.
fn find_input_box(lines: &[String], cursor_line: Option<usize>) -> Option<InputBox> {
    let lines: Vec<(String, String)> = lines.iter().map(|line| split_dim(line)).collect();
    let rules: Vec<usize> = (0..lines.len()).filter(|index| lines[*index].0.starts_with("──")).collect();
    let around_cursor = cursor_line.and_then(|cursor| {
        let below = rules.iter().position(|rule| *rule > cursor)?;
        read_box(&lines[rules[below.checked_sub(1)?] + 1..rules[below]])
    });
    around_cursor.or_else(|| {
        let [.., top, bottom] = rules[..] else { return None };
        read_box(&lines[top + 1..bottom])
    })
}

/// The box starts with "❯" or, in shell mode, "!", followed by a no-break space
/// (menus use a plain one).
fn read_box(lines: &[(String, String)]) -> Option<InputBox> {
    let (texts, hints): (Vec<_>, Vec<_>) = lines.iter().cloned().unzip();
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
