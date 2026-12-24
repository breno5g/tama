//! What clients see of the state.

use serde::Serialize;
use serde_json::Value;

use crate::scripts::{Alert, Job};
use crate::state::Status;

#[derive(Debug, Serialize)]
pub struct Snapshot<'a> {
    pub sessions: Vec<SessionView<'a>>,
    pub requests: Vec<RequestView<'a>>,
    pub alerts: &'a [Alert],
    pub jobs: Vec<&'a Job>,
    pub is_quiet: bool,
}

/// What is worth a notification.
#[derive(Debug, Default, Serialize)]
pub struct Notices<'a> {
    pub requests: Vec<RequestView<'a>>,
    pub finished: Vec<FinishedView<'a>>,
    pub working: Vec<WorkingView<'a>>,
    pub alerts: &'a [Alert],
    pub jobs: Vec<&'a Job>,
}

#[derive(Debug, Serialize)]
pub struct WorkingView<'a> {
    pub session_id: &'a str,
    pub cwd: &'a str,
    /// The name of the repository, wherever in it the session is now.
    pub project: &'a str,
    /// What Claude Code calls the conversation, once it does.
    pub title: Option<&'a str>,
    pub prompt: Option<&'a str>,
    pub started_at: u64,
}

#[derive(Debug, Serialize)]
pub struct FinishedView<'a> {
    pub session_id: &'a str,
    pub cwd: &'a str,
    /// The name of the repository, wherever in it the session is now.
    pub project: &'a str,
    /// What Claude Code calls the conversation, once it does.
    pub title: Option<&'a str>,
    pub status: Status,
    pub last_message: Option<&'a str>,
    pub has_terminal: bool,
    pub finished_at: u64,
    pub suggestion: Option<&'a str>,
}

#[derive(Debug, Serialize)]
pub struct SessionView<'a> {
    pub id: &'a str,
    pub cwd: &'a str,
    /// The name of the repository, wherever in it the session is now.
    pub project: &'a str,
    /// What Claude Code calls the conversation, once it does.
    pub title: Option<&'a str>,
    pub status: Status,
    pub last_prompt: Option<&'a str>,
    pub last_message: Option<&'a str>,
    pub has_terminal: bool,
    pub is_muted: bool,
    pub is_archived: bool,
    /// Emptied by /clear.
    pub is_cleared: bool,
    /// The cleared session it took the place of.
    pub follows: Option<&'a str>,
    pub model: Option<&'a str>,
    /// How much of the model's context is taken.
    pub context_percent: Option<u64>,
    pub suggestion: Option<&'a str>,
    pub updated_at: u64,
}

#[derive(Debug, Serialize)]
pub struct RequestView<'a> {
    pub id: &'a str,
    /// Empty when a script asks; `cwd` is then its name.
    pub session_id: &'a str,
    pub cwd: &'a str,
    /// The name of the repository, wherever in it the session is now.
    pub project: &'a str,
    /// What Claude Code calls the conversation, once it does.
    pub title: Option<&'a str>,
    pub tool_name: &'a str,
    pub tool_input: &'a Value,
    pub created_at: u64,
}
