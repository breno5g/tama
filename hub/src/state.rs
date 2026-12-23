//! What every Claude Code session is doing and what it is waiting for.
//!
//! A permission can be answered on the phone or in the terminal, whichever
//! comes first. Claude Code never says "answered locally", so a request is
//! withdrawn when a later event proves the session moved past it (or when the
//! hook disconnects, which `http` handles).

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::oneshot;

use crate::decision::{AnswerError, Decision, hook_output};
use crate::tmux::Terminal;

/// A session killed without `SessionEnd` leaves the list after this long.
pub const SESSION_TTL_SECS: u64 = 12 * 60 * 60;

#[derive(Debug, Clone, Deserialize)]
pub struct Event {
    session_id: String,
    cwd: String,
    transcript_path: PathBuf,
    /// Set when a subagent, not the main conversation, fired the event.
    agent_id: Option<String>,
    #[serde(flatten)]
    kind: EventKind,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "hook_event_name")]
enum EventKind {
    UserPromptSubmit { prompt: String },
    PermissionRequest { tool_name: String, tool_input: Value },
    PostToolUse { tool_name: String, tool_input: Value },
    PostToolUseFailure { tool_name: String, tool_input: Value },
    PostToolBatch,
    SubagentStop,
    Stop { last_assistant_message: Option<String> },
    StopFailure { last_assistant_message: Option<String> },
    Interrupt,
    SessionEnd,
    #[serde(other)]
    Unknown,
}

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

#[derive(Debug)]
struct Session {
    cwd: String,
    transcript_path: PathBuf,
    terminal: Option<Terminal>,
    status: Status,
    last_prompt: Option<String>,
    last_message: Option<String>,
    updated_at: u64,
}

#[derive(Debug)]
struct Request {
    session_id: String,
    agent_id: Option<String>,
    tool_name: String,
    tool_input: Value,
    created_at: u64,
    reply: oneshot::Sender<Value>,
}

#[derive(Debug, Serialize)]
pub struct Snapshot<'a> {
    sessions: Vec<SessionView<'a>>,
    requests: Vec<RequestView<'a>>,
}

#[derive(Debug, Serialize)]
struct SessionView<'a> {
    id: &'a str,
    cwd: &'a str,
    status: Status,
    last_prompt: Option<&'a str>,
    last_message: Option<&'a str>,
    has_terminal: bool,
    updated_at: u64,
}

#[derive(Debug, Serialize)]
struct RequestView<'a> {
    id: &'a str,
    session_id: &'a str,
    tool_name: &'a str,
    tool_input: &'a Value,
    created_at: u64,
}

#[derive(Debug, Default)]
pub struct State {
    sessions: BTreeMap<String, Session>,
    requests: HashMap<String, Request>,
}

impl State {
    /// Records an event. A permission request also registers `request_id` and
    /// returns the channel its decision will arrive on; the channel closes
    /// without a value when the request is withdrawn.
    pub fn apply(
        &mut self,
        event: Event,
        terminal: Option<Terminal>,
        request_id: String,
        now: u64,
    ) -> Option<oneshot::Receiver<Value>> {
        let Event { session_id, cwd, transcript_path, agent_id, kind } = event;
        self.drop_stale_sessions(now);
        self.withdraw_settled(&session_id, &agent_id, &kind);

        if matches!(kind, EventKind::SessionEnd) {
            self.sessions.remove(&session_id);
            return None;
        }

        let session = self.sessions.entry(session_id.clone()).or_insert(Session {
            cwd: String::new(),
            transcript_path: PathBuf::new(),
            terminal: None,
            status: Status::Working,
            last_prompt: None,
            last_message: None,
            updated_at: now,
        });
        session.cwd = cwd;
        session.transcript_path = transcript_path;
        session.terminal = terminal.or(session.terminal.take());
        session.updated_at = now;

        // A background subagent outlives the turn: it must not flip the
        // session's own status.
        let is_main = agent_id.is_none();
        match kind {
            EventKind::UserPromptSubmit { prompt } => {
                session.status = Status::Working;
                session.last_prompt = Some(prompt);
                session.last_message = None;
            }
            EventKind::Stop { last_assistant_message } if is_main => {
                session.status = Status::Done;
                session.last_message = last_assistant_message;
            }
            EventKind::StopFailure { last_assistant_message } if is_main => {
                session.status = Status::Failed;
                session.last_message = last_assistant_message;
            }
            EventKind::Interrupt => session.status = Status::Idle,
            EventKind::PostToolUse { .. } | EventKind::PostToolUseFailure { .. } | EventKind::PostToolBatch
                if is_main =>
            {
                session.status = Status::Working;
            }
            EventKind::PermissionRequest { tool_name, tool_input } => {
                let (reply, decision) = oneshot::channel();
                self.requests.insert(
                    request_id,
                    Request { session_id, agent_id, tool_name, tool_input, created_at: now, reply },
                );
                return Some(decision);
            }
            _ => {}
        }
        None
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

    pub fn is_waiting(&self, session_id: &str) -> bool {
        self.requests.values().any(|request| request.session_id == session_id)
    }

    pub fn status(&self, session_id: &str) -> Option<Status> {
        self.sessions.get(session_id).map(|session| session.status)
    }

    pub fn terminal(&self, session_id: &str) -> Option<&Terminal> {
        self.sessions.get(session_id)?.terminal.as_ref()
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
                status: if self.is_waiting(id) {
                    Status::Waiting
                } else {
                    session.status
                },
                last_prompt: session.last_prompt.as_deref(),
                last_message: session.last_message.as_deref(),
                has_terminal: session.terminal.is_some(),
                updated_at: session.updated_at,
            })
            .collect();
        sessions.sort_by_key(|session| std::cmp::Reverse(session.updated_at));

        let mut requests: Vec<_> = self
            .requests
            .iter()
            .map(|(id, request)| RequestView {
                id,
                session_id: &request.session_id,
                tool_name: &request.tool_name,
                tool_input: &request.tool_input,
                created_at: request.created_at,
            })
            .collect();
        requests.sort_by_key(|request| (request.created_at, request.id));
        Snapshot { sessions, requests }
    }

    fn drop_stale_sessions(&mut self, now: u64) {
        self.sessions.retain(|_, session| now.saturating_sub(session.updated_at) < SESSION_TTL_SECS);
        self.requests.retain(|_, request| self.sessions.contains_key(&request.session_id));
    }

    // shortcut: a command approved in the terminal stays listed until it
    // finishes, because no event marks the approval itself; revisit if Claude
    // Code gains one.
    fn withdraw_settled(&mut self, session_id: &str, agent_id: &Option<String>, kind: &EventKind) {
        self.requests.retain(|_, request| {
            if request.session_id != session_id {
                return true;
            }
            match kind {
                EventKind::SessionEnd => false,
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
                EventKind::PermissionRequest { .. } | EventKind::Unknown => true,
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
