//! Reads a session's conversation from the JSONL file Claude Code keeps.

use std::fs::File;
use std::io::{self, BufRead, BufReader, Seek, SeekFrom};
use std::path::Path;

use serde::Serialize;
use serde_json::Value;

/// How much of a long conversation is shown when it is opened.
const OPENING_ENTRIES: usize = 300;
const TOOL_TEXT_CHARS: usize = 4_000;

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Entry {
    User { text: String },
    Assistant { text: String },
    Tool { id: String, name: String, input: String },
    Result { id: String, text: String, is_error: bool },
    Finished { duration_ms: u64 },
    Interrupted,
    Compacted,
}

impl Entry {
    pub fn assistant_text(&self) -> Option<&str> {
        match self {
            Entry::Assistant { text } => Some(text),
            _ => None,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Chat {
    pub entries: Vec<Entry>,
    /// Older entries were left out.
    is_partial: bool,
    /// Where to continue reading from.
    pub next: u64,
}

/// Without `after`, returns the end of the conversation. The file only grows,
/// and its last line may still be half written.
// shortcut: prompts undone with /rewind still show; follow `parentUuid` when CHAT-18 is built.
pub fn read_chat(path: &Path, after: Option<u64>) -> io::Result<Chat> {
    let mut file = BufReader::new(File::open(path)?);
    let mut next = after.unwrap_or(0);
    file.seek(SeekFrom::Start(next))?;
    let mut entries = Vec::new();
    let mut line = Vec::new();
    loop {
        line.clear();
        let read = file.read_until(b'\n', &mut line)?;
        if !line.ends_with(b"\n") {
            break;
        }
        next += read as u64;
        if let Ok(record) = serde_json::from_slice(&line) {
            entries.extend(entries_of(&record));
        }
    }
    let excess = if after.is_none() { entries.len().saturating_sub(OPENING_ENTRIES) } else { 0 };
    entries.drain(..excess);
    Ok(Chat { entries, is_partial: excess > 0, next })
}

fn entries_of(record: &Value) -> Vec<Entry> {
    let is_set = |flag: &str| record[flag] == true;
    if is_set("isMeta") || is_set("isSidechain") || is_set("isCompactSummary") {
        return vec![];
    }
    let content = &record["message"]["content"];
    match record["type"].as_str() {
        Some("user") => blocks(content).iter().filter_map(user_entry).collect(),
        Some("assistant") => blocks(content).iter().filter_map(assistant_entry).collect(),
        Some("system") => match record["subtype"].as_str() {
            Some("turn_duration") => {
                record["durationMs"].as_u64().map(|duration_ms| Entry::Finished { duration_ms }).into_iter().collect()
            }
            Some("compact_boundary") => vec![Entry::Compacted],
            _ => vec![],
        },
        // A message sent while Claude was working.
        Some("attachment") => {
            let queued = &record["attachment"];
            let is_message = queued["type"] == "queued_command" && queued["isMeta"] != true;
            if is_message { blocks(&queued["prompt"]).iter().filter_map(user_entry).collect() } else { vec![] }
        }
        _ => vec![],
    }
}

fn blocks(content: &Value) -> Vec<Value> {
    match content {
        Value::String(text) => vec![serde_json::json!({ "type": "text", "text": text })],
        Value::Array(blocks) => blocks.clone(),
        _ => vec![],
    }
}

fn user_entry(block: &Value) -> Option<Entry> {
    match block["type"].as_str()? {
        "text" => typed_by_user(block["text"].as_str()?),
        "image" => Some(Entry::User { text: "[imagem]".into() }),
        "tool_result" => Some(Entry::Result {
            id: block["tool_use_id"].as_str()?.into(),
            text: clip(&plain_text(&block["content"])),
            is_error: block["is_error"] == true,
        }),
        _ => None,
    }
}

fn assistant_entry(block: &Value) -> Option<Entry> {
    match block["type"].as_str()? {
        "text" => {
            let text = block["text"].as_str()?.trim();
            (!text.is_empty()).then(|| Entry::Assistant { text: text.into() })
        }
        "tool_use" => Some(Entry::Tool {
            id: block["id"].as_str()?.into(),
            name: block["name"].as_str()?.into(),
            input: clip(&main_input(&block["input"])),
        }),
        _ => None,
    }
}

/// Claude Code also records commands, their output and notices as user text, wrapped in tags.
fn typed_by_user(text: &str) -> Option<Entry> {
    const NOTICES: [&str; 6] = [
        "<task-notification",
        "<system-reminder",
        "<local-command-",
        "<bash-stdout",
        "<bash-stderr",
        "<artifact-content-",
    ];
    let text = text.trim();
    if text.is_empty() || NOTICES.iter().any(|notice| text.starts_with(notice)) {
        return None;
    }
    if text.starts_with("[Request interrupted by user") {
        return Some(Entry::Interrupted);
    }
    let text = if let Some(command) = tag(text, "bash-input") {
        format!("!{command}")
    } else if let Some(command) = tag(text, "command-name") {
        format!("{command} {}", tag(text, "command-args").unwrap_or_default()).trim().into()
    } else {
        text.into()
    };
    Some(Entry::User { text })
}

fn tag<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let is_wrapped = text.starts_with("<bash-input>") || text.starts_with("<command-");
    let (_, rest) = text.split_once(&format!("<{name}>")).filter(|_| is_wrapped)?;
    Some(rest.split_once(&format!("</{name}>"))?.0)
}

/// The part of a tool's input that says what it does.
fn main_input(input: &Value) -> String {
    ["command", "file_path", "notebook_path", "pattern", "url", "query", "skill", "description", "prompt"]
        .iter()
        .find_map(|key| input[key].as_str())
        .map_or_else(|| input.to_string(), str::to_string)
}

fn plain_text(content: &Value) -> String {
    let text = |block: &Value| match block["type"].as_str() {
        Some("text") => block["text"].as_str().map(str::to_string),
        Some("image") => Some("[imagem]".into()),
        _ => None,
    };
    blocks(content).iter().filter_map(text).collect::<Vec<_>>().join("\n")
}

fn clip(text: &str) -> String {
    match text.char_indices().nth(TOOL_TEXT_CHARS) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.into(),
    }
}

#[cfg(test)]
#[path = "transcript_tests.rs"]
mod tests;
