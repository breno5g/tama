//! Learns the plan limits from what Claude Code gives to its status line, the
//! only place where it tells them. The user's own status line keeps working.

use std::io::{self, Read};
use std::process::Stdio;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

pub const ROUTE: &str = "/statusline";
const SEND_SECS: &str = "1";
const MARK: &str = " statusline";

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
pub struct Window {
    used_percentage: f64,
    resets_at: u64,
}

/// Each one may be missing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize, Serialize)]
pub struct Limits {
    five_hour: Option<Window>,
    seven_day: Option<Window>,
}

impl Limits {
    /// Sessions that were idle still tell what they last knew, so the furthest one counts.
    pub fn merge(&mut self, told: Limits) {
        let latest = |known: Option<Window>, told: Option<Window>| match (known, told) {
            (Some(known), Some(told)) => {
                let is_newer = (told.resets_at, told.used_percentage) > (known.resets_at, known.used_percentage);
                Some(if is_newer { told } else { known })
            }
            (known, told) => told.or(known),
        };
        *self = Limits { five_hour: latest(self.five_hour, told.five_hour), seven_day: latest(self.seven_day, told.seven_day) };
    }

    pub fn current(self, now: u64) -> Limits {
        let open = |window: Option<Window>| window.filter(|window| window.resets_at > now);
        Limits { five_hour: open(self.five_hour), seven_day: open(self.seven_day) }
    }
}

/// Puts the hub in front of the user's status line, which goes as its argument.
pub fn wrap(settings: &mut Value, program: &str, port: u16) -> Result<(), &'static str> {
    unwrap(settings)?;
    let settings = settings.as_object_mut().ok_or("settings is not a JSON object")?;
    let line = settings.entry("statusLine").or_insert_with(|| json!({ "type": "command" }));
    let line = line.as_object_mut().ok_or("\"statusLine\" is not an object")?;
    let original = match line.get("command") {
        Some(Value::String(command)) => format!(" {}", quoted(command)),
        None => String::new(),
        Some(_) => return Err("the command of \"statusLine\" is not text"),
    };
    line.insert("command".into(), json!(format!("TAMA_HUB_PORT={port} {}{MARK}{original}", quoted(program))));
    Ok(())
}

pub fn unwrap(settings: &mut Value) -> Result<(), &'static str> {
    let Some(command) = settings.pointer("/statusLine/command").and_then(Value::as_str) else { return Ok(()) };
    let Some((_, original)) = command.split_once(&format!("'{MARK}")).filter(|_| command.starts_with("TAMA_HUB_PORT=")) else { return Ok(()) };
    if original.is_empty() {
        settings.as_object_mut().ok_or("settings is not a JSON object")?.shift_remove("statusLine");
        return Ok(());
    }
    let original = original.trim().strip_prefix('\'').and_then(|text| text.strip_suffix('\'')).ok_or("the status line was changed by hand")?;
    settings["statusLine"]["command"] = json!(original.replace(r"'\''", "'"));
    Ok(())
}

/// As one word of the shell.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// What Claude Code runs. Returns the exit code of the user's own status line.
pub async fn run(port: u16, original: Option<&str>) -> io::Result<i32> {
    let mut status = Vec::new();
    std::io::stdin().read_to_end(&mut status)?;
    let (_, code) = tokio::join!(send(port, &status), show(original, &status));
    code
}

/// Quietly: this runs all the time, also while the hub is off.
async fn send(port: u16, status: &[u8]) {
    let Ok(status) = serde_json::from_slice::<Value>(status) else { return };
    if status["rate_limits"].is_null() {
        return;
    }
    let url = format!("http://127.0.0.1:{port}{ROUTE}");
    let args = ["--silent", "--max-time", SEND_SECS, "--header", "Content-Type: application/json", "--data", &status["rate_limits"].to_string(), &url];
    let _ = Command::new("curl").args(args).stdout(Stdio::null()).stderr(Stdio::null()).kill_on_drop(true).status().await;
}

async fn show(original: Option<&str>, status: &[u8]) -> io::Result<i32> {
    let Some(original) = original else { return Ok(0) };
    let mut line = Command::new("sh").args(["-c", original]).stdin(Stdio::piped()).kill_on_drop(true).spawn()?;
    let mut stdin = line.stdin.take().expect("stdin is piped");
    // It may not care about what it is told.
    let _ = stdin.write_all(status).await;
    drop(stdin);
    Ok(line.wait().await?.code().unwrap_or(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_status_line_of_the_user() {
        let mine = r#"bash -c 'd=$(ls "$HOME"); exec "$d"'"#;
        for original in [json!({ "model": "opus" }), json!({ "statusLine": { "type": "command", "command": mine, "padding": 0 }, "model": "opus" })] {
            let mut settings = original.clone();
            wrap(&mut settings, "/home/me/tama-hub", 8263).unwrap();
            let wrapped = settings.clone();
            assert_ne!(wrapped, original);
            wrap(&mut settings, "/home/me/tama-hub", 8263).unwrap();
            assert_eq!(settings, wrapped, "only once");
            unwrap(&mut settings).unwrap();
            assert_eq!(settings, original);
            unwrap(&mut settings).unwrap();
            assert_eq!(settings, original);
        }
    }

    #[tokio::test]
    async fn runs_the_status_line_of_the_user() {
        assert_eq!(show(Some("test \"$(cat)\" = hi && exit 3"), b"hi").await.unwrap(), 3);
        let word = std::process::Command::new("sh").args(["-c", &format!("printf %s {}", quoted("it's $HOME"))]).output().unwrap();
        assert_eq!(word.stdout, b"it's $HOME");
    }

    #[test]
    fn believes_the_furthest_session() {
        let limits = |used: f64, resets_at: u64| Limits { five_hour: Some(Window { used_percentage: used, resets_at }), seven_day: None };
        let mut known = Limits::default();
        for (told, expected) in [(limits(40.0, 100), 40.0), (limits(30.0, 100), 40.0), (Limits::default(), 40.0), (limits(2.0, 200), 2.0), (limits(90.0, 100), 2.0)] {
            known.merge(told);
            assert_eq!(known.five_hour.unwrap().used_percentage, expected);
        }
        assert_eq!(known.current(200), Limits::default());
    }
}
