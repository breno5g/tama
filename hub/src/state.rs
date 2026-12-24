//! What every Claude Code session is doing and what it is waiting for.
//!
//! A permission can be answered on the phone or in the terminal, whichever
//! comes first. Claude Code never says "answered locally", so a request is
//! withdrawn when a later event proves the session moved past it (or when the
//! hook disconnects, which `http` handles).

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{Value, json};
use tokio::sync::oneshot;

use crate::decision::{AnswerError, Decision, hook_output};
use crate::event::{Event, EventKind};
use crate::git::project_name;
use crate::pane::Pane;
use crate::scripts::Scripts;
use crate::scripts_api::Question;
use crate::tmux::Terminal;
use crate::transcript::{Latest, typed_prompt};
use crate::views::{FinishedView, Notices, RequestView, SessionView, Snapshot, WorkingView};

/// A session killed without `SessionEnd` leaves the list after this long.
pub const SESSION_TTL_SECS: u64 = 12 * 60 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Working,
    Waiting,
    Done,
    /// The user stopped the turn.
    Idle,
    Failed,
}

pub struct Heading {
    pub title: String,
    pub project: String,
    pub is_muted: bool,
}

#[derive(Debug)]
struct Session {
    cwd: String,
    project: String,
    transcript_path: PathBuf,
    terminal: Option<Terminal>,
    status: Status,
    last_prompt: Option<String>,
    last_message: Option<String>,
    /// When the current turn started.
    started_at: Option<u64>,
    /// When the last turn ended by itself, if that is news to the user;
    /// cleared by the next prompt.
    finished_at: Option<u64>,
    /// Only its requests are worth a notification.
    is_muted: bool,
    /// Out of the way until it has something new.
    is_archived: bool,
    /// Emptied by /clear: a message starts another session in its place.
    is_cleared: bool,
    /// The cleared session it took the place of.
    follows: Option<String>,
    /// The next prompt, as Claude Code suggests it after a turn.
    suggestion: Option<String>,
    writing: Option<Writing>,
    model: Option<String>,
    /// In tokens, like `context_used`.
    context_size: Option<u64>,
    context_used: Option<u64>,
    title: Option<String>,
    updated_at: u64,
}

#[derive(Debug)]
struct Writing {
    message_id: String,
    batches: BTreeMap<u32, String>,
}

#[derive(Debug)]
struct Request {
    session_id: String,
    agent_id: Option<String>,
    tool_name: String,
    tool_input: Value,
    /// Set when a script asks, instead of a session.
    script: Option<String>,
    created_at: u64,
    reply: oneshot::Sender<Value>,
}

#[derive(Debug, Default)]
pub struct State {
    sessions: BTreeMap<String, Session>,
    requests: HashMap<String, Request>,
    pub scripts: Scripts,
    /// Only requests are worth a notification.
    is_quiet: bool,
    /// What happened before the silence ended is not announced late.
    heard_from: u64,
}

impl Session {
    /// The same place, with nothing said.
    fn cleared(self, now: u64) -> Self {
        Session {
            status: Status::Idle,
            last_prompt: None,
            last_message: None,
            started_at: None,
            finished_at: None,
            is_cleared: true,
            suggestion: None,
            writing: None,
            context_used: None,
            title: None,
            updated_at: now,
            ..self
        }
    }
}

impl State {
    pub fn new(is_quiet: bool) -> Self {
        State { is_quiet, ..State::default() }
    }

    /// Records an event. A permission request also registers `request_id` and
    /// returns the channel its decision will arrive on; the channel closes
    /// without a value when the request is withdrawn. With `is_user_here`, a
    /// turn that ends is not worth a notification.
    pub fn apply(
        &mut self,
        event: Event,
        terminal: Option<Terminal>,
        is_user_here: bool,
        request_id: String,
        now: u64,
    ) -> Option<oneshot::Receiver<Value>> {
        // The other starts have nothing to show before the first prompt, or are of a session already here.
        if matches!(event.kind, EventKind::SessionStart { .. }) && !event.is_resume() {
            return None;
        }
        let Event { session_id, cwd, transcript_path, agent_id, model, context_window, kind } = event;
        self.drop_stale_sessions(now);
        self.withdraw_settled(&session_id, &agent_id, &kind);

        if let EventKind::SessionEnd { reason } = kind {
            // Claude Code is still there, but says which conversation comes next only at its first prompt.
            let cleared = self.sessions.remove(&session_id).filter(|session| reason.as_deref() == Some("clear") && session.terminal.is_some());
            if let Some(session) = cleared {
                self.sessions.insert(session_id, session.cleared(now));
            }
            return None;
        }

        let before = terminal.as_ref().filter(|_| !self.sessions.contains_key(&session_id)).and_then(|terminal| self.cleared_in(terminal.pane()));
        let is_muted = before.as_ref().and_then(|id| self.sessions.remove(id)).is_some_and(|session| session.is_muted);

        let session = self.sessions.entry(session_id.clone()).or_insert(Session {
            cwd: String::new(),
            project: String::new(),
            transcript_path: PathBuf::new(),
            terminal: None,
            status: Status::Working,
            last_prompt: None,
            last_message: None,
            started_at: None,
            finished_at: None,
            is_muted,
            is_archived: false,
            is_cleared: false,
            follows: before,
            suggestion: None,
            writing: None,
            model: None,
            context_size: None,
            context_used: None,
            title: None,
            updated_at: now,
        });
        if session.cwd != cwd {
            session.project = project_name(Path::new(&cwd));
            session.cwd = cwd;
        }
        session.transcript_path = transcript_path;
        session.terminal = terminal.or(session.terminal.take());
        session.updated_at = now;

        // A background subagent outlives the turn: it must not flip the
        // session's own status.
        let is_main = agent_id.is_none();
        if is_main {
            session.model = model.or(session.model.take());
            session.context_size = context_window.map(|window| window.tokens).or(session.context_size);
        }
        match kind {
            EventKind::SessionStart { .. } => {
                // The list folds the idle ones away, and this one was just opened.
                session.status = Status::Done;
                session.is_archived = false;
                session.is_cleared = false;
                session.writing = None;
            }
            EventKind::UserPromptSubmit { prompt } => {
                session.status = Status::Working;
                session.is_archived = false;
                // A background task that ends also starts a turn, still about what was last asked.
                session.last_prompt = typed_prompt(&prompt).or(session.last_prompt.take());
                session.last_message = None;
                session.started_at = Some(now);
                session.writing = None;
                session.suggestion = None;
                session.finished_at = None;
            }
            EventKind::Stop { last_assistant_message } if is_main => {
                session.status = Status::Done;
                session.last_message = last_assistant_message;
                session.finished_at = (!is_user_here).then_some(now);
            }
            EventKind::StopFailure { last_assistant_message } if is_main => {
                session.status = Status::Failed;
                session.last_message = last_assistant_message;
                session.finished_at = (!is_user_here).then_some(now);
            }
            EventKind::MessageDisplay { message_id, index, delta } if is_main => {
                let current = session.writing.take().filter(|writing| writing.message_id == message_id);
                let mut writing = current.unwrap_or(Writing { message_id, batches: BTreeMap::new() });
                writing.batches.insert(index, delta);
                session.writing = Some(writing);
            }
            EventKind::Interrupt => session.status = Status::Idle,
            EventKind::PostToolUse { .. } | EventKind::PostToolUseFailure { .. } | EventKind::PostToolBatch
                if is_main =>
            {
                session.status = Status::Working;
            }
            EventKind::PermissionRequest { tool_name, tool_input } => {
                session.is_archived = false;
                let (reply, decision) = oneshot::channel();
                self.requests.insert(
                    request_id,
                    Request { session_id, agent_id, tool_name, tool_input, script: None, created_at: now, reply },
                );
                return Some(decision);
            }
            _ => {}
        }
        None
    }

    pub fn set_quiet(&mut self, is_quiet: bool, now: u64) {
        self.is_quiet = is_quiet;
        self.heard_from = now;
    }

    /// A question of a script, in the shape of Claude's so that it is shown and answered the same way.
    /// `session_id` is the conversation it is asked from, if any.
    pub fn ask(&mut self, question: &Question, session_id: Option<String>, request_id: String, now: u64) -> oneshot::Receiver<Value> {
        let options: Vec<Value> = question.options.iter().map(|option| json!({ "label": option })).collect();
        let tool_input = json!({ "questions": [{ "question": question.text, "options": options }] });
        let (reply, answer) = oneshot::channel();
        if let Some(session) = session_id.as_ref().and_then(|id| self.sessions.get_mut(id)) {
            session.is_archived = false;
        }
        let request = Request {
            session_id: session_id.unwrap_or_default(),
            agent_id: None,
            tool_name: "AskUserQuestion".into(),
            tool_input,
            script: Some(question.origin.clone().unwrap_or_else(|| "script".into())),
            created_at: now,
            reply,
        };
        self.requests.insert(request_id, request);
        answer
    }

    pub fn answer(&mut self, request_id: &str, decision: Decision) -> Result<(), AnswerError> {
        let request = self.requests.get(request_id).ok_or(AnswerError::Gone)?;
        let output = hook_output(&request.tool_name, &request.tool_input, decision)?;
        let request = self.requests.remove(request_id).ok_or(AnswerError::Gone)?;
        request.reply.send(output).map_err(|_| AnswerError::Gone)
    }

    /// Returns whether the request was still open.
    pub fn withdraw(&mut self, request_id: &str) -> bool {
        self.requests.remove(request_id).is_some()
    }

    /// Returns whether the session exists.
    pub fn mute(&mut self, session_id: &str, is_muted: bool) -> bool {
        self.sessions.get_mut(session_id).map(|session| session.is_muted = is_muted).is_some()
    }

    /// Returns whether the session exists. What is archived was seen: its notification goes away.
    pub fn archive(&mut self, session_id: &str, is_archived: bool) -> bool {
        let Some(session) = self.sessions.get_mut(session_id) else { return false };
        session.is_archived = is_archived;
        if is_archived {
            session.finished_at = None;
        }
        true
    }

    /// What was not found keeps what was known: the title may be further back than what was read.
    pub fn use_latest(&mut self, session_id: &str, latest: Latest) {
        // Read from the file of before /clear, it would bring back what was forgotten.
        if let Some(session) = self.sessions.get_mut(session_id).filter(|session| !session.is_cleared) {
            session.context_used = latest.context_used.or(session.context_used);
            session.title = latest.title.or(session.title.take());
        }
    }

    pub fn suggest(&mut self, session_id: &str, suggestion: String) {
        // The next turn may have started while the screen was being read.
        if let Some(session) = self.sessions.get_mut(session_id).filter(|session| session.status == Status::Done) {
            session.suggestion = Some(suggestion);
        }
    }

    /// Forgets sessions whose Claude Code was killed, which fires no event.
    pub fn drop_dead_sessions(&mut self) {
        self.sessions.retain(|_, session| session.terminal.as_ref().is_none_or(Terminal::is_alive));
        self.drop_orphan_requests();
    }

    pub fn is_waiting(&self, session_id: &str) -> bool {
        self.requests.values().any(|request| request.session_id == session_id)
    }

    pub fn status(&self, session_id: &str) -> Option<Status> {
        self.sessions.get(session_id).map(|session| session.status)
    }

    pub fn terminal(&self, session_id: &str) -> Option<&Terminal> {
        self.sessions.get(session_id)?.terminal.as_ref()
    }

    /// The message being written, up to the first batch still on its way.
    pub fn writing(&self, session_id: &str) -> Option<String> {
        let batches = &self.sessions.get(session_id)?.writing.as_ref()?.batches;
        Some((0..).map_while(|index| batches.get(&index)).map(String::as_str).collect())
    }

    pub fn session_in(&self, pane: &Pane) -> Option<String> {
        let is_there = |session: &Session| session.terminal.as_ref().is_some_and(|terminal| terminal.pane() == pane);
        let sessions = self.sessions.iter().filter(|(_, session)| is_there(session));
        // An ended session may not have said so: the latest is the one running.
        sessions.max_by_key(|(_, session)| session.updated_at).map(|(id, _)| id.clone())
    }

    /// What an alert from this session says it is from.
    pub fn heading(&self, session_id: &str) -> Option<Heading> {
        let session = self.sessions.get(session_id)?;
        Some(Heading {
            title: session.title.clone().unwrap_or_else(|| session.project.clone()),
            project: session.project.clone(),
            is_muted: session.is_muted,
        })
    }

    fn cleared_in(&self, pane: &Pane) -> Option<String> {
        self.session_in(pane).filter(|id| self.sessions[id].is_cleared)
    }

    pub fn transcript_path(&self, session_id: &str) -> Option<&PathBuf> {
        self.sessions.get(session_id).map(|session| &session.transcript_path)
    }

    pub fn snapshot(&self) -> Snapshot<'_> {
        let mut sessions: Vec<_> = self
            .sessions
            .iter()
            .map(|(id, session)| SessionView {
                id,
                cwd: &session.cwd,
                project: &session.project,
                title: session.title.as_deref(),
                status: if self.is_waiting(id) {
                    Status::Waiting
                } else {
                    session.status
                },
                last_prompt: session.last_prompt.as_deref(),
                last_message: session.last_message.as_deref(),
                has_terminal: session.terminal.is_some(),
                is_muted: session.is_muted,
                is_archived: session.is_archived,
                is_cleared: session.is_cleared,
                follows: session.follows.as_deref(),
                suggestion: session.suggestion.as_deref(),
                model: session.model.as_deref(),
                context_percent: session.context_used.zip(session.context_size).and_then(|(used, size)| (used * 100).checked_div(size)),
                updated_at: session.updated_at,
            })
            .collect();
        sessions.sort_by_key(|session| std::cmp::Reverse(session.updated_at));

        Snapshot {
            sessions,
            requests: self.request_views(),
            alerts: self.scripts.alerts(),
            jobs: self.scripts.jobs(),
            is_quiet: self.is_quiet,
        }
    }

    /// For a device that hears since `since`.
    pub fn notices(&self, since: u64) -> Notices<'_> {
        let since = since.max(self.heard_from);
        if self.is_quiet {
            return Notices { requests: self.request_views(), ..Notices::default() };
        }
        let audible = || self.sessions.iter().filter(|(_, session)| !session.is_muted);
        let finished = audible().filter_map(|(session_id, session)| {
            Some(FinishedView {
                session_id,
                cwd: &session.cwd,
                project: &session.project,
                title: session.title.as_deref(),
                status: session.status,
                last_message: session.last_message.as_deref(),
                has_terminal: session.terminal.is_some(),
                finished_at: session.finished_at.filter(|at| *at >= since)?,
                suggestion: session.suggestion.as_deref(),
            })
        });
        // Without a terminal it is likely a script, and could not be stopped anyway.
        let is_working = |id: &str, session: &Session| {
            session.status == Status::Working && session.terminal.is_some() && !self.is_waiting(id)
        };
        let working = audible().filter(|(id, session)| is_working(id, session)).filter_map(|(session_id, session)| {
            Some(WorkingView {
                session_id,
                cwd: &session.cwd,
                project: &session.project,
                title: session.title.as_deref(),
                prompt: session.last_prompt.as_deref(),
                started_at: session.started_at?,
            })
        });
        Notices {
            requests: self.request_views(),
            finished: finished.collect(),
            working: working.collect(),
            alerts: self.scripts.alerts_since(since),
            jobs: self.scripts.noticed_jobs(),
        }
    }

    fn request_views(&self) -> Vec<RequestView<'_>> {
        let mut requests: Vec<_> = self
            .requests
            .iter()
            .map(|(id, request)| RequestView {
                id,
                session_id: &request.session_id,
                cwd: request.script.as_deref().unwrap_or_else(|| {
                    self.sessions.get(&request.session_id).map_or("", |session| &session.cwd)
                }),
                project: request.script.as_deref().unwrap_or_else(|| {
                    self.sessions.get(&request.session_id).map_or("", |session| &session.project)
                }),
                title: self.sessions.get(&request.session_id).and_then(|session| session.title.as_deref()),
                tool_name: &request.tool_name,
                tool_input: &request.tool_input,
                created_at: request.created_at,
            })
            .collect();
        requests.sort_by_key(|request| (request.created_at, request.id));
        requests
    }

    fn drop_stale_sessions(&mut self, now: u64) {
        self.sessions.retain(|_, session| now.saturating_sub(session.updated_at) < SESSION_TTL_SECS);
        self.drop_orphan_requests();
    }

    fn drop_orphan_requests(&mut self) {
        self.requests.retain(|_, request| request.script.is_some() || self.sessions.contains_key(&request.session_id));
    }

    // shortcut: a command approved in the terminal stays listed until it
    // finishes, because no event marks the approval itself; revisit if Claude
    // Code gains one.
    fn withdraw_settled(&mut self, session_id: &str, agent_id: &Option<String>, kind: &EventKind) {
        self.requests.retain(|_, request| {
            // A script withdraws its own, by ending.
            if request.script.is_some() || request.session_id != session_id {
                return true;
            }
            match kind {
                EventKind::SessionEnd { .. } => false,
                EventKind::PostToolUse { tool_name, tool_input }
                | EventKind::PostToolUseFailure { tool_name, tool_input } => {
                    request.agent_id != *agent_id || !is_same_call(request, tool_name, tool_input)
                }
                EventKind::UserPromptSubmit { .. }
                | EventKind::PostToolBatch
                | EventKind::SubagentStop
                | EventKind::Stop { .. }
                | EventKind::StopFailure { .. }
                | EventKind::Interrupt => request.agent_id != *agent_id,
                EventKind::SessionStart { .. } | EventKind::PermissionRequest { .. } | EventKind::MessageDisplay { .. } | EventKind::Unknown => true,
            }
        });
    }
}

// An answered question comes back with `answers` added to its input.
fn is_same_call(request: &Request, tool_name: &str, tool_input: &Value) -> bool {
    request.tool_name == tool_name
        && match tool_name {
            "AskUserQuestion" => request.tool_input["questions"] == tool_input["questions"],
            _ => request.tool_input == *tool_input,
        }
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
