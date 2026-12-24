//! Goes back to before a prompt, through the menu of `/rewind`: Claude Code
//! has no other way. Each step is confirmed on the screen before the next.

use std::time::Duration;

use tokio::time::sleep;

use crate::pane::TypeError;
use crate::refusal::Refusal;
use crate::tmux::{Terminal, squeeze};

const REDRAW_PAUSE: Duration = Duration::from_millis(40);
const REDRAW_ATTEMPTS: usize = 40;
/// Claude Code keeps 100 checkpoints.
const MAX_STEPS: usize = 150;
const TITLE: &str = "Rewind";
const CONFIRMATION: &str = "Restore to the point before";
const CONVERSATION: &str = "Restore conversation";
const CODE_AND_CONVERSATION: &str = "Restore code and conversation";

/// What is below the title of the menu.
#[derive(Debug, Clone, PartialEq)]
struct Menu(Vec<String>);

impl Menu {
    fn find(lines: &[String]) -> Option<Self> {
        let lines: Vec<String> = lines.iter().map(|line| plain(line).trim().to_string()).collect();
        let title = lines.iter().rposition(|line| line == TITLE)?;
        Some(Menu(lines[title + 1..].iter().filter(|line| !line.is_empty()).cloned().collect()))
    }

    fn selected(&self) -> Option<&str> {
        self.0.iter().find_map(|line| line.strip_prefix("❯ ")).map(str::trim)
    }

    fn is_confirmation(&self) -> bool {
        self.0.first().is_some_and(|line| line.starts_with(CONFIRMATION))
    }

    /// The prompt it asks about.
    fn quoted(&self) -> Option<&str> {
        self.0.iter().find_map(|line| line.strip_prefix('│')).map(str::trim)
    }

    /// The number that chooses an option.
    fn number_of(&self, option: &str) -> Option<&str> {
        self.0.iter().find_map(|line| line.trim_start_matches("❯ ").split_once(". ").filter(|(_, name)| name.trim() == option)).map(|(number, _)| number)
    }
}

/// Without the colour codes.
fn plain(line: &str) -> String {
    let mut parts = line.split("\x1b[");
    let start = parts.next().unwrap_or_default();
    std::iter::once(start).chain(parts.filter_map(|part| part.split_once('m')).map(|(_, text)| text)).collect()
}

/// The menu shows only the start of a long prompt, or of one with several lines, and then "…".
fn is_start_of(shown: &str, prompt: &str) -> bool {
    let (shown, prompt) = (squeeze(shown), squeeze(prompt));
    match shown.strip_suffix('…') {
        Some(start) => !start.is_empty() && prompt.starts_with(start),
        None => shown == prompt,
    }
}

/// `nth` counts from the latest one, among those with the same text: 1 is the last.
pub async fn rewind(terminal: &Terminal, prompt: &str, nth: usize, restores_code: bool) -> Result<(), Refusal> {
    if !terminal.typed().await?.ok_or(TypeError::Dialog)?.is_empty() {
        return Err(Refusal::Draft);
    }
    terminal.type_text("/rewind").await?;
    terminal.wait_for_box(|typed| typed == Some("/rewind")).await?;
    terminal.press("Enter").await?;
    let done = choose(terminal, prompt, nth, restores_code).await;
    if done.is_err() {
        leave(terminal).await?;
        return done;
    }
    // Claude Code writes the old prompt in its box; here it goes to the phone's.
    if terminal.wait_for_box(|typed| typed.is_some_and(|typed| !typed.is_empty())).await.is_ok() {
        terminal.press("Escape").await?;
        terminal.press("Escape").await?;
    }
    Ok(())
}

async fn choose(terminal: &Terminal, prompt: &str, nth: usize, restores_code: bool) -> Result<(), Refusal> {
    let mut menu = wait_for(terminal, |menu| menu.selected().is_some()).await?;
    let mut found = 0;
    for _ in 0..MAX_STEPS {
        terminal.press("Up").await?;
        let before = menu;
        // At the top nothing changes.
        menu = wait_for(terminal, |menu| *menu != before && menu.selected().is_some()).await.map_err(|_| Refusal::NoPrompt)?;
        found += usize::from(menu.selected().is_some_and(|shown| is_start_of(shown, prompt)));
        if found == nth {
            break;
        }
    }
    if found != nth {
        return Err(Refusal::NoPrompt);
    }
    terminal.press("Enter").await?;
    let menu = wait_for(terminal, Menu::is_confirmation).await?;
    // The first line is enough: the list already matched.
    let first_line = prompt.trim().lines().next().unwrap_or_default();
    if !menu.quoted().is_some_and(|shown| is_start_of(shown, prompt) || squeeze(first_line).starts_with(squeeze(shown).trim_end_matches('…'))) {
        return Err(Refusal::NoPrompt);
    }
    let option = if restores_code { CODE_AND_CONVERSATION } else { CONVERSATION };
    let number = menu.number_of(option).ok_or(if restores_code { Refusal::NoCode } else { Refusal::Typing(TypeError::Dialog) })?;
    terminal.type_text(number).await?;
    for _ in 0..REDRAW_ATTEMPTS * 3 {
        if terminal.typed().await?.is_some() {
            return Ok(());
        }
        sleep(REDRAW_PAUSE).await;
    }
    Err(TypeError::Unconfirmed.into())
}

/// Also waits for the screen to settle: a late redraw would look like one more step.
async fn wait_for(terminal: &Terminal, is_expected: impl Fn(&Menu) -> bool) -> Result<Menu, TypeError> {
    let mut last = None;
    for _ in 0..REDRAW_ATTEMPTS {
        let menu = Menu::find(terminal.screen().await?.lines()).filter(&is_expected);
        if menu.is_some() && menu == last {
            return menu.ok_or(TypeError::Unconfirmed);
        }
        last = menu;
        sleep(REDRAW_PAUSE).await;
    }
    Err(TypeError::Unconfirmed)
}

/// Closes the menu, and nothing else: Escape would mean something in the input box.
async fn leave(terminal: &Terminal) -> Result<(), TypeError> {
    for _ in 0..3 {
        if terminal.typed().await?.is_some() || Menu::find(terminal.screen().await?.lines()).is_none() {
            return Ok(());
        }
        terminal.press("Escape").await?;
        sleep(REDRAW_PAUSE * 8).await;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu(text: &str) -> Menu {
        Menu::find(&text.lines().map(str::to_string).collect::<Vec<_>>()).unwrap()
    }

    #[test]
    fn reads_the_list() {
        let list = menu("❯ Rewind\n  \x1b[1mRewind\x1b[0m\n\n  Restore the code…\n\n    one\n    No code changes\n\n  \x1b[38;5;153m❯ Reply only: four…\x1b[0m\n    (current)");
        assert_eq!(list.selected(), Some("Reply only: four…"));
        assert!(!list.is_confirmation());
        assert!(Menu::find(&["❯ hi".into()]).is_none());
    }

    #[test]
    fn reads_the_options() {
        let asked = menu("  Rewind\n\n  Restore to the point before you sent this message:\n\n  \x1b[2m│ three\x1b[0m\n  │ (5s ago)\n\n  ❯ 1. Restore code and conversation\n    2. Restore conversation\n    3. Restore code");
        assert!(asked.is_confirmation());
        assert_eq!(asked.quoted(), Some("three"));
        assert_eq!((asked.number_of(CONVERSATION), asked.number_of(CODE_AND_CONVERSATION)), (Some("2"), Some("1")));
        assert_eq!(asked.number_of("Restore"), None);
    }

    #[test]
    fn recognizes_a_prompt_cut_short() {
        assert!(is_start_of("continue", "continue ") && !is_start_of("continue", "continue the tests"));
        assert!(is_start_of("Reply only: four…", "Reply only: four\nsecond line"));
        assert!(!is_start_of("…", "anything") && !is_start_of("Reply only: five…", "Reply only: four"));
    }
}
