//! Reads a session's conversation from the JSONL file Claude Code keeps.

use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// How much of a long conversation is shown when it is opened.
const OPENING_ENTRIES: usize = 300;
const TOOL_TEXT_CHARS: usize = 4_000;
/// Enough for the last answer, unless a huge file was read after it.
const TAIL_BYTES: u64 = 512 * 1024;

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Entry {
    User { text: String },
    Assistant { text: String },
    Tool { id: String, name: String, input: String },
    Result { id: String, text: String, is_error: bool, diff: Option<Diff> },
    /// A change in Claude's task list; `subject` comes only when it is created.
    Task { id: String, subject: Option<String>, status: String },
    Thinking { text: String },
    /// Read apart, with `read_image`: `at` and `index` say where it is.
    /// `tool_id` is the tool that returned it; without one, the user sent it.
    Image { at: u64, index: usize, tool_id: Option<String> },
    Finished { duration_ms: u64 },
    Interrupted,
    Compacted,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Diff {
    added: usize,
    removed: usize,
    text: String,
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

/// Subagents keep their conversations in files of their own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Thread {
    Main,
    Agent,
}

/// Without `after`, returns the end of the conversation. The file only grows,
/// and its last line may still be half written.
// shortcut: prompts undone with /rewind still show; follow `parentUuid` when CHAT-18 is built.
pub fn read_chat(path: &Path, thread: Thread, after: Option<u64>) -> io::Result<Chat> {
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
        let at = next;
        next += read as u64;
        if let Ok(record) = serde_json::from_slice(&line)
            && !is_hidden(&record, thread)
        {
            entries.extend(entries_of(&record));
            let place = |(index, (tool_id, _))| Entry::Image { at, index, tool_id };
            entries.extend(images_of(&record).into_iter().enumerate().map(place));
        }
    }
    let excess = if after.is_none() { entries.len().saturating_sub(OPENING_ENTRIES) } else { 0 };
    let is_kept = |index: usize, entry: &Entry| index >= excess || matches!(entry, Entry::Task { .. });
    let entries = entries.into_iter().enumerate().filter(|(index, entry)| is_kept(*index, entry)).map(|(_, entry)| entry);
    Ok(Chat { entries: entries.collect(), is_partial: excess > 0, next })
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
pub struct Image {
    media_type: String,
    /// In base64, as Claude Code keeps it.
    data: String,
}

pub fn read_image(path: &Path, at: u64, index: usize) -> io::Result<Option<Image>> {
    let mut file = BufReader::new(File::open(path)?);
    file.seek(SeekFrom::Start(at))?;
    let mut line = Vec::new();
    file.read_until(b'\n', &mut line)?;
    let Ok(record) = serde_json::from_slice(&line) else { return Ok(None) };
    let source = images_of(&record).into_iter().nth(index).map(|(_, source)| source);
    Ok(source.and_then(|source| serde_json::from_value(source).ok()))
}

/// The source of each image, with the tool that returned it.
fn images_of(record: &Value) -> Vec<(Option<String>, Value)> {
    let source = |block: &Value| (block["type"] == "image").then(|| block["source"].clone()).filter(|source| source["type"] == "base64");
    let images = |block: Value| match block["type"].as_str() {
        Some("tool_result") => {
            let tool_id = block["tool_use_id"].as_str().map(str::to_string);
            blocks(&block["content"]).iter().filter_map(source).map(|source| (tool_id.clone(), source)).collect()
        }
        _ => source(&block).map(|source| (None, source)).into_iter().collect::<Vec<_>>(),
    };
    let content = if record["type"] == "attachment" { &record["attachment"]["prompt"] } else { &record["message"]["content"] };
    blocks(content).into_iter().flat_map(images).collect()
}

/// Tokens taken by the conversation, as of Claude's last answer.
pub fn read_context_used(path: &Path) -> io::Result<Option<u64>> {
    let mut file = File::open(path)?;
    let start = file.metadata()?.len().saturating_sub(TAIL_BYTES);
    file.seek(SeekFrom::Start(start))?;
    let mut tail = Vec::new();
    file.read_to_end(&mut tail)?;
    Ok(tail.rsplit(|byte| *byte == b'\n').filter_map(|line| serde_json::from_slice(line).ok()).find_map(|record| context_used(&record)))
}

fn context_used(record: &Value) -> Option<u64> {
    if record["type"] != "assistant" || record["isSidechain"] == true {
        return None;
    }
    let usage = &record["message"]["usage"];
    let tokens = ["input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens", "output_tokens"];
    // Notices that Claude Code writes itself, such as API errors, use none.
    Some(tokens.iter().filter_map(|kind| usage[kind].as_u64()).sum()).filter(|used| *used > 0)
}

fn is_hidden(record: &Value, thread: Thread) -> bool {
    let is_set = |flag: &str| record[flag] == true;
    let is_other_thread = thread == Thread::Main && is_set("isSidechain");
    is_set("isMeta") || is_set("isCompactSummary") || is_other_thread
}

fn entries_of(record: &Value) -> Vec<Entry> {
    let content = &record["message"]["content"];
    match record["type"].as_str() {
        Some("user") => {
            let outcome = &record["toolUseResult"];
            let entries = blocks(content).into_iter().filter_map(|block| user_entry(&block)).map(|entry| match entry {
                Entry::Result { id, text, is_error, .. } => Entry::Result { id, text, is_error, diff: diff_of(outcome) },
                other => other,
            });
            entries.chain(task_change(outcome)).collect()
        }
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
        "tool_result" => Some(Entry::Result {
            id: block["tool_use_id"].as_str()?.into(),
            text: clip(&plain_text(&block["content"])),
            is_error: block["is_error"] == true,
            diff: None,
        }),
        _ => None,
    }
}

/// What an edit changed, which Claude Code records with its result.
fn diff_of(outcome: &Value) -> Option<Diff> {
    let lines: Vec<String> = if outcome["type"] == "create" {
        outcome["content"].as_str()?.lines().map(|line| format!("+{line}")).collect()
    } else {
        let hunk_lines = |hunk: &Value| {
            let header = format!("@@ linha {}", hunk["newStart"]);
            let lines = hunk["lines"].as_array().cloned().unwrap_or_default();
            std::iter::once(header).chain(lines.iter().filter_map(Value::as_str).map(str::to_string)).collect::<Vec<_>>()
        };
        outcome["structuredPatch"].as_array()?.iter().flat_map(hunk_lines).collect()
    };
    let count = |sign: char| lines.iter().filter(|line| line.starts_with(sign)).count();
    let (added, removed) = (count('+'), count('-'));
    (added + removed > 0).then(|| Diff { added, removed, text: clip(&lines.join("\n")) })
}

fn task_change(outcome: &Value) -> Option<Entry> {
    let text = |value: &Value| value.as_str().map(str::to_string);
    if let Some(id) = text(&outcome["task"]["id"]) {
        let status = text(&outcome["task"]["status"]).unwrap_or_else(|| "pending".into());
        return Some(Entry::Task { id, subject: text(&outcome["task"]["subject"]), status });
    }
    Some(Entry::Task { id: text(&outcome["taskId"])?, subject: None, status: text(&outcome["statusChange"]["to"])? })
}

fn assistant_entry(block: &Value) -> Option<Entry> {
    match block["type"].as_str()? {
        "thinking" => {
            // Often empty: Claude Code only records that it happened.
            let text = block["thinking"].as_str()?.trim();
            (!text.is_empty()).then(|| Entry::Thinking { text: text.into() })
        }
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
