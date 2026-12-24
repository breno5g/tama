//! The subagents of a session. Claude Code keeps each one's conversation next
//! to the session's own.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

const DESCRIPTION: &str = ".meta.json";

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Meta {
    agent_type: String,
    description: Option<String>,
    tool_use_id: Option<String>,
    finished: bool,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Agent {
    id: String,
    kind: String,
    description: Option<String>,
    /// The tool call that started it.
    tool_id: Option<String>,
    is_finished: bool,
    updated_at: u64,
}

/// The latest first.
pub fn list(session_transcript: &Path) -> Vec<Agent> {
    let files = fs::read_dir(folder(session_transcript)).into_iter().flatten().flatten();
    let mut agents: Vec<Agent> = files.filter_map(|file| read_agent(&file.path())).collect();
    agents.sort_by_key(|agent| std::cmp::Reverse(agent.updated_at));
    agents
}

/// Where the conversation of a subagent is, if there is one with this id.
pub fn transcript(session_transcript: &Path, id: &str) -> Option<PathBuf> {
    let is_id = !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'));
    let path = folder(session_transcript).join(format!("agent-{id}.jsonl"));
    (is_id && path.is_file()).then_some(path)
}

fn folder(session_transcript: &Path) -> PathBuf {
    session_transcript.with_extension("").join("subagents")
}

fn read_agent(path: &Path) -> Option<Agent> {
    let id = path.file_name()?.to_str()?.strip_prefix("agent-")?.strip_suffix(DESCRIPTION)?;
    let meta: Meta = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    let conversation = fs::metadata(path.with_file_name(format!("agent-{id}.jsonl"))).ok()?;
    let updated_at = conversation.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs();
    Some(Agent {
        id: id.into(),
        kind: meta.agent_type,
        description: meta.description,
        tool_id: meta.tool_use_id,
        is_finished: meta.finished,
        updated_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_agents_of_a_session() {
        let dir = std::env::temp_dir().join(format!("tama-agents-{}", std::process::id()));
        let session = dir.join("s1.jsonl");
        assert_eq!(list(&session), []);
        let agents = dir.join("s1/subagents");
        fs::create_dir_all(&agents).unwrap();
        fs::write(agents.join("agent-a1.jsonl"), "{}\n").unwrap();
        let meta = r#"{"agentType":"Explore","description":"Look","toolUseId":"t1","other":1}"#;
        fs::write(agents.join("agent-a1.meta.json"), meta).unwrap();
        fs::write(agents.join("agent-a2.meta.json"), "half writ").unwrap();

        let found = list(&session);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].id.as_str(), found[0].kind.as_str(), found[0].is_finished), ("a1", "Explore", false));
        assert_eq!(transcript(&session, "a1"), Some(agents.join("agent-a1.jsonl")));
        assert_eq!(transcript(&session, "../../s1"), None);
        fs::remove_dir_all(&dir).unwrap();
    }
}
