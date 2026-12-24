//! What the Claude sessions of this computer spent, from their transcripts.

use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

use crate::http::epoch_secs;

const DAY_SECS: u64 = 24 * 60 * 60;
pub const MAX_DAYS: u64 = 30;
const SHOWN_SESSIONS: usize = 15;
const WEB_SEARCH_USD: f64 = 0.01;
/// Above this many tokens in the prompt, Haiku 5.5 costs `LONG_PROMPT_FACTOR` times more.
const LONG_PROMPT: u64 = 100_000;
const LONG_PROMPT_FACTOR: f64 = 5.0;
const FAST_FACTOR: f64 = 2.0;

/// Dollars per million tokens: input, cache read and output.
// shortcut: checked on 2026-12-24 at platform.claude.com/docs/en/about-claude/pricing; a new model shows only tokens until it is added.
const PRICES: [(&str, [f64; 3]); 19] = [
    ("claude-fable-5-2", [8.0, 0.2, 40.0]),
    ("claude-mythos-5-2", [8.0, 0.2, 40.0]),
    ("claude-fable-5-1", [10.0, 0.25, 50.0]),
    ("claude-mythos-5-1", [10.0, 0.25, 50.0]),
    ("claude-fable-5", [10.0, 1.0, 50.0]),
    ("claude-mythos-5", [10.0, 1.0, 50.0]),
    ("claude-opus-5-6", [4.0, 0.2, 20.0]),
    ("claude-opus-5-5", [4.0, 0.2, 20.0]),
    ("claude-opus-5", [5.0, 0.5, 25.0]),
    ("claude-opus-4-8", [5.0, 0.5, 25.0]),
    ("claude-opus-4-7", [5.0, 0.5, 25.0]),
    ("claude-opus-4-6", [5.0, 0.5, 25.0]),
    ("claude-opus-4-5", [5.0, 0.5, 25.0]),
    ("claude-sonnet-5-6", [2.0, 0.1, 10.0]),
    ("claude-sonnet-5-5", [2.0, 0.1, 10.0]),
    ("claude-sonnet-5", [2.0, 0.2, 10.0]),
    ("claude-sonnet-4-6", [3.0, 0.3, 15.0]),
    ("claude-haiku-5-5", [0.1, 0.01, 0.5]),
    ("claude-haiku-4-5", [1.0, 0.1, 5.0]),
];

#[derive(Deserialize)]
struct Record {
    #[serde(rename = "type")]
    kind: String,
    timestamp: Option<String>,
    cwd: Option<PathBuf>,
    message: Option<Message>,
}

#[derive(Deserialize)]
struct Message {
    id: Option<String>,
    model: Option<String>,
    usage: Option<Tokens>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct Tokens {
    input_tokens: u64,
    output_tokens: u64,
    cache_read_input_tokens: u64,
    cache_creation_input_tokens: u64,
    cache_creation: Option<CacheWrites>,
    server_tool_use: Option<ServerTools>,
    speed: Option<String>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct CacheWrites {
    ephemeral_1h_input_tokens: u64,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct ServerTools {
    web_search_requests: u64,
}

impl Tokens {
    fn prompt(&self) -> u64 {
        self.input_tokens + self.cache_read_input_tokens + self.cache_creation_input_tokens
    }

    /// In dollars, at the price of the API. `None` for a model without a known price.
    fn cost(&self, model: &str) -> Option<f64> {
        let (name, [input, cache_read, output]) = PRICES.iter().find(|(name, _)| *name == family(model))?;
        let hour_writes = self.cache_creation.as_ref().map_or(0, |writes| writes.ephemeral_1h_input_tokens);
        let short_writes = self.cache_creation_input_tokens.saturating_sub(hour_writes);
        let input_units = self.input_tokens as f64 + 1.25 * short_writes as f64 + 2.0 * hour_writes as f64;
        let millions = input_units * input + self.cache_read_input_tokens as f64 * cache_read + self.output_tokens as f64 * output;
        let fast = if self.speed.as_deref() == Some("fast") { FAST_FACTOR } else { 1.0 };
        let long = if *name == "claude-haiku-5-5" && self.prompt() > LONG_PROMPT { LONG_PROMPT_FACTOR } else { 1.0 };
        let searches = self.server_tool_use.as_ref().map_or(0, |tools| tools.web_search_requests);
        Some(millions / 1e6 * fast * long + searches as f64 * WEB_SEARCH_USD)
    }
}

/// The model without its date: "claude-haiku-4-5-20251001" is "claude-haiku-4-5".
fn family(model: &str) -> &str {
    let model = model.split('[').next().unwrap_or(model);
    match model.rsplit_once('-') {
        Some((name, date)) if date.len() == 8 && date.bytes().all(|byte| byte.is_ascii_digit()) => name,
        _ => model,
    }
}

struct Answer {
    at: u64,
    model: String,
    session: String,
    tokens: Tokens,
}

#[derive(Debug, Default, Serialize)]
pub struct Spent {
    /// Of the models with a known price.
    cost: f64,
    tokens: u64,
    is_priced: bool,
}

impl Spent {
    fn add(&mut self, answer: &Answer) {
        let cost = answer.tokens.cost(&answer.model);
        self.is_priced = cost.is_some() && (self.is_priced || self.tokens == 0);
        self.cost += cost.unwrap_or_default();
        self.tokens += answer.tokens.prompt() + answer.tokens.output_tokens;
    }
}

#[derive(Debug, Serialize)]
pub struct DayOfModel {
    /// 0 is today.
    days_ago: u64,
    model: String,
    #[serde(flatten)]
    spent: Spent,
}

#[derive(Debug, Serialize)]
pub struct SessionSpent {
    id: String,
    cwd: PathBuf,
    last_at: u64,
    #[serde(flatten)]
    spent: Spent,
}

#[derive(Debug, Serialize)]
pub struct Usage {
    days: Vec<DayOfModel>,
    /// The most expensive ones.
    sessions: Vec<SessionSpent>,
}

/// What was already read, so that only what is new is read again.
#[derive(Default)]
pub struct Ledger {
    read_until: HashMap<PathBuf, u64>,
    /// By message: a transcript repeats it for each block, and a forked session copies it.
    answers: HashMap<String, Answer>,
    folders: HashMap<String, PathBuf>,
}

impl Ledger {
    pub fn update(&mut self, projects: &Path) {
        let oldest = SystemTime::now() - Duration::from_secs((MAX_DAYS + 1) * DAY_SECS);
        let mut files = Vec::new();
        find_transcripts(projects, oldest, &mut files);
        // The original of a forked session before its copies.
        files.sort();
        for (_, path) in files {
            if let Err(e) = self.read(projects, &path) {
                eprintln!("usage: {}: {e}", path.display());
            }
        }
        let oldest = epoch_secs().saturating_sub((MAX_DAYS + 1) * DAY_SECS);
        self.answers.retain(|_, answer| answer.at >= oldest);
    }

    fn read(&mut self, projects: &Path, path: &Path) -> io::Result<()> {
        // Subagents are in <project>/<session>/subagents/.
        let session = path.strip_prefix(projects).ok().and_then(|path| path.iter().nth(1)).unwrap_or_default();
        let session = Path::new(session).file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let mut file = File::open(path)?;
        let known = self.read_until.get(path).copied().unwrap_or(0);
        let size = file.metadata()?.len();
        let mut position = if size < known { 0 } else { known };
        file.seek(SeekFrom::Start(position))?;
        let mut lines = BufReader::with_capacity(1 << 20, file);
        let mut line = Vec::new();
        // A line without its end is still being written.
        while lines.read_until(b'\n', &mut line)? > 0 && line.ends_with(b"\n") {
            position += line.len() as u64;
            // Most of a transcript is not about usage, and this is much faster than reading it as JSON.
            if let Some(text) = str::from_utf8(&line).ok().filter(|text| text.contains("\"usage\"")) {
                self.note(text, &session);
            }
            line.clear();
        }
        self.read_until.insert(path.into(), position);
        Ok(())
    }

    fn note(&mut self, line: &str, session: &str) {
        let Ok(Record { kind, timestamp, cwd, message: Some(message) }) = serde_json::from_str(line) else { return };
        let (Some(id), Some(model), Some(tokens)) = (message.id, message.model, message.usage) else { return };
        let Some(at) = timestamp.and_then(|time| epoch_of(&time)) else { return };
        if kind != "assistant" || tokens.prompt() + tokens.output_tokens == 0 {
            return;
        }
        if let Some(cwd) = cwd {
            self.folders.entry(session.into()).or_insert(cwd);
        }
        let answer = self.answers.entry(id).or_insert_with(|| Answer { at, model, session: session.into(), tokens: tokens.clone() });
        // The first records may come before the answer is complete.
        if tokens.output_tokens > answer.tokens.output_tokens {
            answer.tokens = tokens;
        }
    }

    /// The last `days`, counting today, where a day starts at midnight `offset_secs` ahead of UTC.
    // shortcut: a change to or from daylight saving time moves one hour of the days before it.
    pub fn usage(&self, days: u64, offset_secs: i64, now: u64) -> Usage {
        let day_of = |at: u64| at.saturating_add_signed(offset_secs) / DAY_SECS;
        let today = day_of(now);
        let mut by_day: BTreeMap<(u64, &str), Spent> = BTreeMap::new();
        let mut by_session: HashMap<&str, (u64, Spent)> = HashMap::new();
        for answer in self.answers.values() {
            let days_ago = today.saturating_sub(day_of(answer.at));
            if days_ago >= days {
                continue;
            }
            by_day.entry((days_ago, family(&answer.model))).or_default().add(answer);
            let (last_at, spent) = by_session.entry(&answer.session).or_default();
            *last_at = answer.at.max(*last_at);
            spent.add(answer);
        }
        let mut sessions: Vec<SessionSpent> = by_session
            .into_iter()
            .map(|(id, (last_at, spent))| SessionSpent { id: id.into(), cwd: self.folders.get(id).cloned().unwrap_or_default(), last_at, spent })
            .collect();
        sessions.sort_by(|a, b| b.spent.cost.total_cmp(&a.spent.cost));
        sessions.truncate(SHOWN_SESSIONS);
        let days = by_day.into_iter().map(|((days_ago, model), spent)| DayOfModel { days_ago, model: model.into(), spent }).collect();
        Usage { days, sessions }
    }
}

fn find_transcripts(dir: &Path, oldest: SystemTime, found: &mut Vec<(SystemTime, PathBuf)>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let (path, Ok(about)) = (entry.path(), entry.metadata()) else { continue };
        if about.is_dir() {
            find_transcripts(&path, oldest, found);
        } else if path.extension().is_some_and(|kind| kind == "jsonl")
            && let Ok(modified) = about.modified()
            && modified >= oldest
        {
            found.push((about.created().unwrap_or(modified), path));
        }
    }
}

/// Of a time such as "2026-12-24T12:30:00.000Z".
fn epoch_of(time: &str) -> Option<u64> {
    let number = |from: usize, to: usize| time.get(from..to)?.parse::<u64>().ok();
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    // Years from March, so that the leap day is the last one.
    let (year, month) = if month > 2 { (year, month - 3) } else { (year.checked_sub(1)?, month + 9) };
    let days = 365 * year + year / 4 - year / 100 + year / 400 + (153 * month + 2) / 5 + day;
    let since_1970 = days.checked_sub(719_469)?;
    Some(since_1970 * DAY_SECS + number(11, 13)? * 3600 + number(14, 16)? * 60 + number(17, 19)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn tokens(value: serde_json::Value) -> Tokens {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn reads_the_time() {
        assert_eq!(epoch_of("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(epoch_of("2024-02-29T23:59:59.123Z"), Some(1_709_251_199));
        assert_eq!(epoch_of("2026-12-24T12:30:00.000Z"), Some(1_798_115_400));
        assert_eq!(epoch_of("soon"), None);
    }

    #[test]
    fn prices_each_kind_of_token() {
        let million = 1_000_000;
        let all = json!({
            "input_tokens": million, "output_tokens": million, "cache_read_input_tokens": million,
            "cache_creation_input_tokens": 2 * million, "cache_creation": { "ephemeral_1h_input_tokens": million }
        });
        // 4 + 20 + 0.20 + 5 + 8
        assert!((tokens(all.clone()).cost("claude-opus-5-6").unwrap() - 37.2).abs() < 1e-9);
        let mut fast = all;
        fast["speed"] = json!("fast");
        assert!((tokens(fast).cost("claude-opus-5-6[1m]").unwrap() - 74.4).abs() < 1e-9);
        let haiku = |input: u64| tokens(json!({ "input_tokens": input })).cost("claude-haiku-5-5-20261001").unwrap();
        assert!((haiku(100_000) - 0.01).abs() < 1e-9 && (haiku(200_000) - 0.1).abs() < 1e-9);
        assert!(tokens(json!({ "input_tokens": 1 })).cost("claude-opus-9").is_none());
    }

    #[test]
    fn counts_each_answer_once_and_only_what_is_new() {
        let dir = std::env::temp_dir().join(format!("tama-usage-{}", std::process::id()));
        let agents = dir.join("-work/s1/subagents");
        fs::create_dir_all(&agents).unwrap();
        let now = epoch_of("2026-12-24T12:00:00Z").unwrap();
        let line = |id: &str, time: &str, output: u64| {
            let message = json!({ "id": id, "model": "claude-opus-5-6", "usage": { "output_tokens": output } });
            json!({ "type": "assistant", "timestamp": time, "cwd": "/work", "message": message }).to_string() + "\n"
        };
        let (main, copy) = (dir.join("-work/s1.jsonl"), dir.join("-work/s2.jsonl"));
        // The same answer, first incomplete; then one of 23:00 yesterday where the user is.
        let start = line("a", "2026-12-24T11:00:00Z", 1) + &line("a", "2026-12-24T11:00:01Z", 100_000) + &line("b", "2026-12-24T02:00:00Z", 50_000);
        fs::write(&main, &start).unwrap();
        fs::write(&copy, line("a", "2026-12-24T11:00:01Z", 100_000)).unwrap();
        fs::write(agents.join("x.jsonl"), line("c", "2026-12-24T11:30:00Z", 100_000)).unwrap();

        let mut ledger = Ledger::default();
        for path in [&main, &copy, &agents.join("x.jsonl")] {
            ledger.read(&dir, path).unwrap();
        }
        let usage = ledger.usage(7, -3 * 3600, now);
        let costs: Vec<(u64, f64)> = usage.days.iter().map(|day| (day.days_ago, day.spent.cost)).collect();
        assert_eq!(costs, [(0, 4.0), (1, 1.0)]);
        assert_eq!((usage.sessions.len(), usage.sessions[0].id.as_str(), usage.sessions[0].spent.cost), (1, "s1", 5.0));
        assert_eq!(ledger.usage(1, -3 * 3600, now).days.len(), 1);

        let half = line("d", "2026-12-24T11:40:00Z", 50_000);
        fs::write(&main, format!("{start}{}", &half[..40])).unwrap();
        ledger.read(&dir, &main).unwrap();
        assert_eq!(ledger.answers.len(), 3, "a line still being written waits");
        fs::write(&main, start + &half).unwrap();
        ledger.read(&dir, &main).unwrap();
        assert_eq!(ledger.answers.len(), 4);
        fs::remove_dir_all(dir).unwrap();
    }
}
