//! The commands a session left running in the background.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;
use tokio::process::Command;

const SHOWN_BYTES: u64 = 64 * 1024;
const NOTICE: &str = "<task-notification>";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Shell {
    id: String,
    command: String,
    description: Option<String>,
    /// As Claude Code tells it at the end: "completed", "failed" or "killed".
    status: Option<String>,
    exit_code: Option<i32>,
    is_running: bool,
    #[serde(skip)]
    output: PathBuf,
}

#[derive(Debug, Serialize)]
pub struct Output {
    text: String,
    /// The start was left out.
    is_partial: bool,
    is_running: bool,
}

/// The latest first.
pub fn list(transcript: &Path) -> io::Result<Vec<Shell>> {
    let mut commands: HashMap<String, Value> = HashMap::new();
    let mut shells: Vec<Shell> = Vec::new();
    for line in BufReader::new(File::open(transcript)?).lines() {
        let line = line?;
        // Most lines are about something else, and reading them as JSON is slow.
        let is_call = line.contains("\"tool_use\"") && line.contains("\"command\"");
        if !is_call && !line.contains("\"backgroundTaskId\"") && !line.contains(NOTICE) {
            continue;
        }
        let Ok(record) = serde_json::from_str::<Value>(&line) else { continue };
        let content = &record["message"]["content"];
        for block in content.as_array().into_iter().flatten() {
            if block["type"] == "tool_use" && let Some(id) = block["id"].as_str() {
                commands.insert(id.into(), block["input"].clone());
            }
        }
        let outcome = &record["toolUseResult"];
        if let (Some(id), Some(output)) = (outcome["backgroundTaskId"].as_str(), outcome["backgroundOutputPath"].as_str()) {
            let input = content[0]["tool_use_id"].as_str().and_then(|call| commands.get(call)).cloned().unwrap_or_default();
            shells.push(Shell {
                id: id.into(),
                command: input["command"].as_str().unwrap_or_default().into(),
                description: input["description"].as_str().map(str::to_string),
                status: None,
                exit_code: None,
                is_running: false,
                output: output.into(),
            });
        }
        if let Some((id, status, exit_code)) = ending(&record)
            && let Some(shell) = shells.iter_mut().find(|shell| shell.id == id)
        {
            (shell.status, shell.exit_code) = (Some(status), exit_code);
        }
    }
    let unfinished: Vec<&mut Shell> = shells.iter_mut().filter(|shell| shell.status.is_none()).collect();
    if !unfinished.is_empty() {
        let writers = writers();
        for shell in unfinished {
            shell.is_running = writers.iter().any(|(_, output)| *output == shell.output);
        }
    }
    shells.reverse();
    Ok(shells)
}

/// Claude Code tells Claude that a command ended. A conversation may also quote such a notice.
fn ending(record: &Value) -> Option<(String, String, Option<i32>)> {
    let content = &record["message"]["content"];
    let texts = [&record["content"], &record["attachment"]["prompt"], content, &content[0]["text"]];
    let notice = texts.into_iter().filter_map(Value::as_str).find(|text| text.trim_start().starts_with(NOTICE))?;
    let tag = |name: &str| Some(notice.split_once(&format!("<{name}>"))?.1.split_once(&format!("</{name}>"))?.0.to_string());
    let exit_code = tag("summary").and_then(|summary| summary.rsplit_once("exit code ")?.1.trim_end_matches(')').parse().ok());
    Some((tag("task-id")?, tag("status")?, exit_code))
}

/// The processes whose output goes to a file.
// shortcut: reads /proc, so Linux only; replace it when the hub gets a macOS build.
fn writers() -> Vec<(u32, PathBuf)> {
    let processes = fs::read_dir("/proc").into_iter().flatten().flatten();
    let pids = processes.filter_map(|process| process.file_name().to_str()?.parse::<u32>().ok());
    pids.filter_map(|pid| Some((pid, fs::read_link(format!("/proc/{pid}/fd/1")).ok()?))).collect()
}

fn is_running(shell: &Shell) -> bool {
    writers().iter().any(|(_, output)| *output == shell.output)
}

pub fn read(transcript: &Path, id: &str) -> io::Result<Output> {
    let shell = find(transcript, id)?;
    let is_running = is_running(&shell);
    let mut file = File::open(&shell.output).map_err(|_| io::Error::other("no_output"))?;
    let start = file.metadata()?.len().saturating_sub(SHOWN_BYTES);
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    file.take(SHOWN_BYTES).read_to_end(&mut bytes)?;
    Ok(Output { text: String::from_utf8_lossy(&bytes).into_owned(), is_partial: start > 0, is_running })
}

/// Asks every process of the command to end.
pub async fn stop(transcript: &Path, id: &str) -> io::Result<()> {
    let shell = find(transcript, id)?;
    let pids: Vec<String> = writers().into_iter().filter(|(_, output)| *output == shell.output).map(|(pid, _)| pid.to_string()).collect();
    if pids.is_empty() {
        return Err(io::Error::other("not_running"));
    }
    // Some may end by themselves meanwhile, which is not a failure.
    Command::new("kill").arg("-TERM").args(pids).stderr(std::process::Stdio::null()).status().await.map(drop)
}

fn find(transcript: &Path, id: &str) -> io::Result<Shell> {
    list(transcript)?.into_iter().find(|shell| shell.id == id).ok_or_else(|| io::Error::other("no_output"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn follows_a_command_until_it_ends() {
        let dir = std::env::temp_dir().join(format!("tama-shells-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (transcript, output) = (dir.join("s1.jsonl"), dir.join("b1.output"));
        let call = json!({ "message": { "content": [{ "type": "tool_use", "id": "t1", "input": { "command": "sleep 30", "description": "Wait" } }] } });
        let result = json!({ "message": { "content": [{ "tool_use_id": "t1" }] }, "toolUseResult": { "backgroundTaskId": "b1", "backgroundOutputPath": output } });
        let notice = "<task-notification>\n<task-id>b1</task-id>\n<status>failed</status>\n<summary>Command \"x\" failed (exit code 143)</summary>";
        let quoted = json!({ "message": { "content": format!("look: {notice}") } });
        fs::write(&transcript, format!("{call}\n{result}\n{quoted}\n")).unwrap();
        let mut child = std::process::Command::new("sh").args(["-c", "echo hi; sleep 30"]).stdout(File::create(&output).unwrap()).spawn().unwrap();
        while fs::read(&output).unwrap().is_empty() {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }

        let shell = list(&transcript).unwrap().remove(0);
        assert_eq!((shell.command.as_str(), shell.description.as_deref(), shell.is_running, shell.status), ("sleep 30", Some("Wait"), true, None));
        assert_eq!(read(&transcript, "b1").unwrap().text, "hi\n");
        assert!(read(&transcript, "b2").is_err());
        stop(&transcript, "b1").await.unwrap();
        child.wait().unwrap();
        while is_running(&find(&transcript, "b1").unwrap()) {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        assert!(stop(&transcript, "b1").await.is_err());

        fs::write(&transcript, format!("{call}\n{result}\n{}\n", json!({ "type": "queue-operation", "content": notice }))).unwrap();
        let shell = list(&transcript).unwrap().remove(0);
        assert_eq!((shell.status.as_deref(), shell.exit_code, shell.is_running), (Some("failed"), Some(143), false));
        fs::remove_dir_all(dir).unwrap();
    }
}
