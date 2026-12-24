//! What clients see of the state.

use serde::Serialize;
use serde_json::Value;

use crate::state::Status;

#[derive(Debug, Serialize)]
pub struct Snapshot<'a> {
    pub sessions: Vec<SessionView<'a>>,
    pub requests: Vec<RequestView<'a>>,
}

/// What is worth a notification.
#[derive(Debug, Serialize)]
pub struct Notices<'a> {
    pub requests: Vec<RequestView<'a>>,
    pub finished: Vec<FinishedView<'a>>,
    pub working: Vec<WorkingView<'a>>,
}

#[derive(Debug, Serialize)]
pub struct WorkingView<'a> {
    pub session_id: &'a str,
    pub cwd: &'a str,
    pub prompt: Option<&'a str>,
    pub started_at: u64,
}

#[derive(Debug, Serialize)]
pub struct FinishedView<'a> {
    pub session_id: &'a str,
    pub cwd: &'a str,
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
    pub status: Status,
    pub last_prompt: Option<&'a str>,
    pub last_message: Option<&'a str>,
    pub has_terminal: bool,
    pub is_muted: bool,
    pub model: Option<&'a str>,
    /// How much of the model's context is taken.
    pub context_percent: Option<u64>,
    pub suggestion: Option<&'a str>,
    pub updated_at: u64,
}

#[derive(Debug, Serialize)]
pub struct RequestView<'a> {
    pub id: &'a str,
    pub session_id: &'a str,
    pub cwd: &'a str,
    pub tool_name: &'a str,
    pub tool_input: &'a Value,
    pub created_at: u64,
}
