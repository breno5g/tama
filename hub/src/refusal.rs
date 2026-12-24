use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;

use crate::pane::TypeError;

/// Why nothing was typed, or why it is not certain that it worked.
pub enum Refusal {
    NoSession,
    NoImage,
    NoTerminal,
    NoFolder,
    NoTmux,
    /// The menu to go back does not have it.
    NoPrompt,
    NoCode,
    /// Something is already typed in the terminal.
    Draft,
    Waiting,
    NotWorking,
    StillWorking,
    Typing(TypeError),
}

impl From<TypeError> for Refusal {
    fn from(error: TypeError) -> Self {
        Refusal::Typing(error)
    }
}

impl IntoResponse for Refusal {
    fn into_response(self) -> Response {
        let (status, error) = match self {
            Refusal::NoSession => (StatusCode::NOT_FOUND, "no_session"),
            Refusal::NoImage => (StatusCode::NOT_FOUND, "no_image"),
            Refusal::NoTerminal => (StatusCode::CONFLICT, "no_terminal"),
            Refusal::NoFolder => (StatusCode::UNPROCESSABLE_ENTITY, "no_folder"),
            Refusal::NoTmux => (StatusCode::BAD_GATEWAY, "no_tmux"),
            Refusal::NoPrompt => (StatusCode::UNPROCESSABLE_ENTITY, "no_prompt"),
            Refusal::NoCode => (StatusCode::UNPROCESSABLE_ENTITY, "no_code"),
            Refusal::Draft => (StatusCode::CONFLICT, "draft"),
            Refusal::Waiting => (StatusCode::CONFLICT, "waiting"),
            Refusal::NotWorking => (StatusCode::CONFLICT, "not_working"),
            Refusal::StillWorking => (StatusCode::CONFLICT, "still_working"),
            Refusal::Typing(TypeError::Gone) => (StatusCode::CONFLICT, "gone"),
            Refusal::Typing(TypeError::Dialog) => (StatusCode::CONFLICT, "dialog"),
            Refusal::Typing(TypeError::Unconfirmed) => (StatusCode::CONFLICT, "unconfirmed"),
            Refusal::Typing(TypeError::Invalid(reason)) => (StatusCode::UNPROCESSABLE_ENTITY, reason),
        };
        (status, Json(json!({ "error": error }))).into_response()
    }
}
