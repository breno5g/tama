use super::*;

const RULE: &str = "\x1b[38;5;244m────────────";

fn screen(content: &str) -> String {
    format!("● Done.\n{RULE}\n{content}\n{RULE}\n  ⏸ manual mode on")
}

fn box_in(screen: &str) -> Option<InputBox> {
    find_input_box(&screen.lines().map(str::to_string).collect::<Vec<_>>(), None)
}

#[test]
fn prefers_the_box_with_the_cursor_to_an_old_copy() {
    let resized = format!("{}\n{}", screen("❯\u{a0}typed now"), screen("❯\u{a0}"));
    let lines: Vec<String> = resized.lines().map(str::to_string).collect();
    let typed = |cursor_line| find_input_box(&lines, cursor_line).map(|input| input.typed);
    assert_eq!(typed(Some(2)).as_deref(), Some("typednow"));
    assert_eq!(typed(Some(0)).as_deref(), Some(""), "the cursor is in no box");
    assert_eq!(typed(None).as_deref(), Some(""));
}

#[test]
fn reads_what_is_written_in_the_input_box() {
    for (content, expected) in [
        ("\x1b[39m❯\u{a0}", ""),
        ("\x1b[39m❯\u{a0}\x1b[2mTry \"fix lint errors\"\x1b[0m", ""),
        ("\x1b[39m❯\u{a0}my draft\n  second line", "mydraftsecondline"),
        ("!\u{a0}\x1b[39mls", "!ls"),
    ] {
        assert_eq!(box_in(&screen(content)).map(|input| input.typed).as_deref(), Some(expected), "{content:?}");
    }
}

#[test]
fn reads_the_suggested_prompt() {
    let hint = |content: &str| box_in(&screen(content)).map(|input| input.hint);
    assert_eq!(hint("\x1b[39m❯\u{a0}\x1b[2mstart the tests\x1b[0m").as_deref(), Some("start the tests"));
    assert_eq!(hint("❯\u{a0}\x1b[2mstart the tests and  \x1b[0m\n\x1b[2m  report\x1b[0m").as_deref(), Some("start the tests and report"));
    assert_eq!(hint("❯\u{a0}typed").as_deref(), Some(""));
}

#[test]
fn finds_no_input_box_behind_a_dialog() {
    let dialog = format!("❯\u{a0}run it\n{RULE}\n Do you want to proceed?\n ❯ 1. Yes\n   2. No");
    assert_eq!(box_in(&dialog), None);
    assert_eq!(box_in(&screen("❯ 1. Yes")), None);
    assert_eq!(box_in("$ "), None);
}

#[test]
fn keeps_enter_from_doing_something_else() {
    assert_eq!(typeable(" see @src/a.rs "), Ok("see @src/a.rs ".into()));
    assert_eq!(typeable("a \\"), Ok("a \\ ".into()));
    assert_eq!(typeable("a\r\n\tb"), Ok("a\n    b".into()));
    for refused in ["", " \n ", "a\x1b[Ab", "a\x03"] {
        assert!(typeable(refused).is_err(), "{refused:?}");
    }
}

#[test]
fn tells_whether_claude_holds_the_terminal() {
    assert_eq!(parse_foreground_tty("7 (my (odd) name) S 1 7 7 34819 7 0"), Some(34819));
    assert_eq!(parse_foreground_tty("7 (claude) S 1 7 7 34819 99 0"), None, "in the background");
    assert_eq!(parse_foreground_tty("7 (claude) S 1 7 7 0 -1 0"), None, "without a terminal");
}

#[test]
fn refuses_hooks_from_outside_tmux() {
    let pid = std::process::id().to_string();
    assert_eq!(Terminal::from_hook("", "", &pid), None);
    assert_eq!(Terminal::from_hook("/tmp/s,1,0", "0; kill-server", &pid), None);
    assert_eq!(Terminal::from_hook("/tmp/s,1,0", "%1", "4294967295"), None);
}
