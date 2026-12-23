//! What the user decided, in the shape Claude Code's PermissionRequest hook expects.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PlanMode {
    Default,
    AcceptEdits,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "decision", rename_all = "lowercase")]
pub enum Decision {
    Allow {
        /// For plans only: what Claude may do without asking while it carries the plan out.
        mode: Option<PlanMode>,
    },
    Deny { message: Option<String> },
    Answer { answers: Map<String, Value> },
}

#[derive(Debug, PartialEq)]
pub enum AnswerError {
    /// Already answered, here or in the terminal.
    Gone,
    Invalid(&'static str),
}

pub fn hook_output(tool_name: &str, tool_input: &Value, decision: Decision) -> Result<Value, AnswerError> {
    let is_question = tool_name == "AskUserQuestion";
    let decision = match decision {
        Decision::Deny { message } => {
            json!({ "behavior": "deny", "message": message.unwrap_or_else(|| "Denied by the user from tama".into()) })
        }
        Decision::Allow { .. } if is_question => return Err(AnswerError::Invalid("a question needs answers")),
        // Claude Code only accepts a remote plan approval that echoes its input.
        Decision::Allow { mode } if tool_name == "ExitPlanMode" => {
            let mode = mode.unwrap_or(PlanMode::Default);
            json!({
                "behavior": "allow",
                "updatedInput": tool_input,
                "updatedPermissions": [{ "type": "setMode", "mode": mode, "destination": "session" }],
            })
        }
        Decision::Allow { mode: Some(_) } => return Err(AnswerError::Invalid("only a plan takes a mode")),
        Decision::Allow { mode: None } => json!({ "behavior": "allow" }),
        Decision::Answer { .. } if !is_question => return Err(AnswerError::Invalid("only a question takes answers")),
        Decision::Answer { answers } => {
            let is_complete = tool_input["questions"].as_array().is_some_and(|questions| {
                questions.iter().all(|question| {
                    question["question"]
                        .as_str()
                        .and_then(|text| answers.get(text)?.as_str())
                        .is_some_and(|answer| !answer.trim().is_empty())
                })
            });
            if !is_complete {
                return Err(AnswerError::Invalid("every question needs a text answer"));
            }
            let mut updated_input = tool_input.clone();
            updated_input["answers"] = Value::Object(answers);
            json!({ "behavior": "allow", "updatedInput": updated_input })
        }
    };
    Ok(json!({ "hookSpecificOutput": { "hookEventName": "PermissionRequest", "decision": decision } }))
}
