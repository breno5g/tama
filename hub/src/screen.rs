//! What a pane shows, and lending its window the size of a phone.

use std::process::Command;
use std::time::Duration;

use serde::Serialize;

use crate::pane::{Pane, TypeError};
use crate::random_hex;

pub const FIELDS: &str = "#{pane_tty}\t#{cursor_x}\t#{cursor_y}\t#{cursor_flag}\t#{history_size}";
const HISTORY_LINES: u64 = 2_000;
const RESTORE_DELAY: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Screen {
    /// With the colour codes of the terminal, which carry over between lines.
    lines: Vec<String>,
    cursor: Option<(u32, u32)>,
    history: u64,
}

/// Only what changed: a spinner redraws one line several times per second.
#[derive(Debug, PartialEq, Serialize)]
pub struct ScreenUpdate<'a> {
    height: usize,
    changed: Vec<(usize, &'a str)>,
    cursor: Option<(u32, u32)>,
    /// How many lines scrolled off the top.
    history: u64,
}

#[derive(Debug, Serialize)]
pub struct History {
    /// The number of its first line, to ask for the same start again.
    from: u64,
    text: String,
}

/// The size of a client that wants the window to fit it.
#[derive(Debug, Clone, Copy)]
pub struct Fit {
    pub cols: u32,
    pub rows: u32,
}

impl Screen {
    /// Reads `FIELDS` and the captured lines; also returns the tty of the pane.
    pub fn parse(output: &str) -> Option<(String, Self)> {
        let (fields, text) = output.split_once('\n')?;
        let [tty, x, y, is_visible, history] = fields.split('\t').collect::<Vec<_>>()[..] else { return None };
        let cursor = (is_visible == "1").then_some((x.parse().ok()?, y.parse().ok()?));
        let lines = text.lines().map(str::to_string).collect();
        Some((tty.into(), Screen { lines, cursor, history: history.parse().ok()? }))
    }

    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    pub fn cursor_line(&self) -> Option<usize> {
        self.cursor.map(|(_, line)| line as usize)
    }

    pub fn update_from<'a>(&'a self, shown: &Screen) -> ScreenUpdate<'a> {
        let is_new = |(index, line): &(usize, &String)| shown.lines.get(*index) != Some(line);
        ScreenUpdate {
            height: self.lines.len(),
            changed: self.lines.iter().enumerate().filter(is_new).map(|(index, line)| (index, line.as_str())).collect(),
            cursor: self.cursor,
            history: self.history,
        }
    }
}

/// The lines above the screen, from line number `from` or the latest ones.
pub async fn history(pane: &Pane, from: Option<u64>) -> Result<History, TypeError> {
    let size = pane.show("#{history_size}").await?.parse::<u64>().map_err(|_| TypeError::Gone)?;
    let from = from.unwrap_or(0).max(size.saturating_sub(HISTORY_LINES));
    if from >= size {
        return Ok(History { from: size, text: String::new() });
    }
    let start = format!("-{}", size - from);
    let text = pane.tmux(&["capture-pane", "-p", "-e", "-S", &start, "-E", "-1", "-t", pane.id()]).await?;
    Ok(History { from, text })
}

/// Gives the window back its size when the client leaves.
pub struct Fitted {
    pane: Pane,
    owner: String,
}

// Kept in tmux itself, so that a hub that was killed can still undo it.
const ORIGINAL: &str = "@tama_original";
/// The latest client to fit the window: one that left before it must not undo that.
const OWNER: &str = "@tama_owner";

impl Fitted {
    pub async fn new(pane: Pane, Fit { cols, rows }: Fit) -> Result<Self, TypeError> {
        let (cols, rows) = (cols.clamp(20, 500).to_string(), rows.clamp(10, 200).to_string());
        let id = pane.id();
        if pane.show("#{@tama_original}").await?.is_empty() {
            let original = pane.show("#{window_width} #{window_height} #{window_zoomed_flag}").await?;
            pane.tmux(&["set-option", "-w", "-t", id, ORIGINAL, &original]).await?;
        }
        let owner = random_hex(8);
        pane.tmux(&["set-option", "-w", "-t", id, OWNER, &owner]).await?;
        let fitted = Fitted { pane: pane.clone(), owner };
        // The other panes of the window would take part of the narrow screen.
        if pane.show("#{window_panes} #{window_zoomed_flag}").await?.split_once(' ').is_some_and(|(panes, zoomed)| panes != "1" && zoomed == "0") {
            pane.tmux(&["resize-pane", "-Z", "-t", id]).await?;
        }
        pane.tmux(&["resize-window", "-t", id, "-x", &cols, "-y", &rows]).await?;
        Ok(fitted)
    }
}

impl Drop for Fitted {
    fn drop(&mut self) {
        let (pane, owner) = (self.pane.clone(), self.owner.clone());
        // Going to the chat and back, or losing the network for a moment, must
        // not resize the window twice: programs leave garbage when redrawing.
        std::thread::spawn(move || {
            std::thread::sleep(RESTORE_DELAY);
            restore(pane.socket(), pane.id(), Some(&owner));
        });
    }
}

/// Undoes what a killed hub left behind.
pub fn restore_all() {
    let socket = crate::pane::user_socket();
    let listing = Command::new("tmux").args(["-S", &socket, "list-windows", "-a", "-F", "#{pane_id} #{@tama_original}"]).output();
    let listing = listing.map(|output| String::from_utf8_lossy(&output.stdout).into_owned()).unwrap_or_default();
    listing.lines().filter_map(|line| line.split_once(' ')).filter(|(_, original)| !original.is_empty()).for_each(|(pane, _)| {
        restore(&socket, pane, None);
    });
}

fn restore(socket: &str, pane: &str, owner: Option<&str>) {
    let tmux = |args: &[&str]| {
        let output = Command::new("tmux").args(["-S", socket]).args(args).output().ok().filter(|output| output.status.success())?;
        Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
    };
    let Some(state) = tmux(&["display-message", "-p", "-t", pane, "#{@tama_owner} #{window_zoomed_flag} #{@tama_original}"]) else {
        return;
    };
    let [current_owner, is_zoomed, cols, rows, was_zoomed] = state.split(' ').collect::<Vec<_>>()[..] else { return };
    if owner.is_some_and(|owner| owner != current_owner) {
        return;
    }
    if is_zoomed == "1" && was_zoomed == "0" {
        tmux(&["resize-pane", "-Z", "-t", pane]);
    }
    tmux(&["resize-window", "-t", pane, "-x", cols, "-y", rows]);
    // From here on the window follows the computer's terminal again.
    tmux(&["set-option", "-w", "-u", "-t", pane, "window-size"]);
    tmux(&["set-option", "-w", "-u", "-t", pane, OWNER]);
    tmux(&["set-option", "-w", "-u", "-t", pane, ORIGINAL]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sends_only_the_lines_that_changed() {
        let (tty, before) = Screen::parse("/dev/pts/3\t2\t1\t1\t40\none\ntwo\nthree\n").unwrap();
        assert_eq!((tty.as_str(), before.cursor, before.history), ("/dev/pts/3", Some((2, 1)), 40));
        assert_eq!(before.update_from(&Screen::default()).changed, [(0, "one"), (1, "two"), (2, "three")]);
        let (_, after) = Screen::parse("/dev/pts/3\t0\t0\t0\t41\none\n2\n").unwrap();
        let update = ScreenUpdate { height: 2, changed: vec![(1, "2")], cursor: None, history: 41 };
        assert_eq!(after.update_from(&before), update);
    }
}
