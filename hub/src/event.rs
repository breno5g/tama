//! What Claude Code's hooks report.

use std::path::PathBuf;

use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Clone, Deserialize)]
pub struct Event {
    pub session_id: String,
    pub cwd: String,
    pub transcript_path: PathBuf,
    /// Set when a subagent, not the main conversation, fired the event.
    pub agent_id: Option<String>,
    /// The model and the size of its context, on the events that follow a tool or a turn.
    pub model: Option<String>,
    pub context_window: Option<ContextWindow>,
    #[serde(flatten)]
    pub kind: EventKind,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ContextWindow {
    #[serde(rename = "context_window_size")]
    pub tokens: u64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "hook_event_name")]
pub enum EventKind {
    SessionStart { source: String },
    UserPromptSubmit { prompt: String },
    PermissionRequest { tool_name: String, tool_input: Value },
    PostToolUse { tool_name: String, tool_input: Value },
    PostToolUseFailure { tool_name: String, tool_input: Value },
    PostToolBatch,
    SubagentStop,
    /// A batch of lines of the message being written. The hooks run in the
    /// background, so batches may arrive out of order.
    MessageDisplay { message_id: String, index: u32, delta: String },
    Stop { last_assistant_message: Option<String> },
    StopFailure { last_assistant_message: Option<String> },
    Interrupt,
    SessionEnd {
        #[serde(default)]
        reason: Option<String>,
    },
    #[serde(other)]
    Unknown,
}

impl Event {
    /// These come many per second, and only matter to who is reading the chat.
    pub fn is_display(&self) -> bool {
        matches!(self.kind, EventKind::MessageDisplay { .. })
    }

    /// A conversation opened again, by `claude --resume` or `/resume`.
    pub fn is_resume(&self) -> bool {
        matches!(&self.kind, EventKind::SessionStart { source } if source == "resume")
    }

    pub fn ends_turn(&self) -> bool {
        self.agent_id.is_none() && matches!(self.kind, EventKind::Stop { .. } | EventKind::StopFailure { .. })
    }
}
