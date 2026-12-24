//! More about a session over HTTP: going back, background commands and shortcuts for a message.

use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;

use crate::http::Hub;
use crate::live::session_transcript;
use crate::pane::TypeError;
use crate::refusal::Refusal;
use crate::review_api::Failure;
use crate::rewind;
use crate::setup::claude_dir;
use crate::shells::{self, Output, Shell};
use crate::shortcuts::{self, Skill};
use crate::state::Status;

pub fn routes() -> Router<Arc<Hub>> {
    Router::new()
        .route("/api/sessions/{id}/rewind", post(go_back))
        .route("/api/sessions/{id}/shells", get(list_shells))
        .route("/api/sessions/{id}/shells/{shell}", get(read_shell))
        .route("/api/sessions/{id}/shells/{shell}/stop", post(stop_shell))
        .route("/api/skills", get(skills))
        .route("/api/prompts", get(prompts))
}

#[derive(Deserialize)]
struct Point {
    prompt: String,
    /// Among the prompts with this text, counting from the latest.
    nth: usize,
    restores_code: bool,
}

async fn go_back(State(hub): State<Arc<Hub>>, Path(id): Path<String>, Json(point): Json<Point>) -> Result<StatusCode, Refusal> {
    if point.nth == 0 || point.prompt.trim().is_empty() {
        return Err(Refusal::NoPrompt);
    }
    // Finishes even if the phone disconnects: the menu is never left open.
    let going = tokio::spawn(async move {
        let _typing = hub.typing.lock().await;
        let terminal = hub.free_terminal(&id)?;
        if hub.read(|state| state.status(&id) == Some(Status::Working)) {
            return Err(Refusal::StillWorking);
        }
        rewind::rewind(&terminal, &point.prompt, point.nth, point.restores_code).await
    });
    going.await.unwrap_or(Err(Refusal::Typing(TypeError::Unconfirmed)))?;
    Ok(StatusCode::NO_CONTENT)
}

fn transcript(hub: &Hub, id: &str) -> Result<PathBuf, Failure> {
    session_transcript(hub, id).map_err(|_| io::Error::other("no_session").into())
}

async fn list_shells(State(hub): State<Arc<Hub>>, Path(id): Path<String>) -> Result<Json<Vec<Shell>>, Failure> {
    let path = transcript(&hub, &id)?;
    Ok(Json(tokio::task::spawn_blocking(move || shells::list(&path)).await.map_err(io::Error::other)??))
}

async fn read_shell(State(hub): State<Arc<Hub>>, Path((id, shell)): Path<(String, String)>) -> Result<Json<Output>, Failure> {
    let path = transcript(&hub, &id)?;
    Ok(Json(tokio::task::spawn_blocking(move || shells::read(&path, &shell)).await.map_err(io::Error::other)??))
}

async fn stop_shell(State(hub): State<Arc<Hub>>, Path((id, shell)): Path<(String, String)>) -> Result<StatusCode, Failure> {
    shells::stop(&transcript(&hub, &id)?, &shell).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Folder {
    dir: PathBuf,
    #[serde(default)]
    text: String,
}

async fn skills(Query(folder): Query<Folder>) -> Result<Json<Vec<Skill>>, Failure> {
    Ok(Json(shortcuts::skills(&claude_dir()?, &folder.dir)))
}

async fn prompts(Query(folder): Query<Folder>) -> Result<Json<Vec<String>>, Failure> {
    Ok(Json(shortcuts::prompts(&claude_dir()?, &folder.dir, &folder.text)?))
}
