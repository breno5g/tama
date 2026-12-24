//! What scripts call: alerts, questions and jobs. And the switch that silences this computer.

use std::io;
use std::path::Path as FilePath;
use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::process::Command;

use crate::files::{self, Content};
use crate::http::{Hub, OpenRequest, epoch_secs};
use crate::options::Options;
use crate::pane::Pane;
use crate::presence;
use crate::random_hex;
use crate::review_api::{self, Failure};
use crate::scripts::{JobEnd, JobUpdate, NewAlert};
use crate::servers;

pub const ALERTS: &str = "/api/alerts";
pub const SHOWS: &str = "/api/shows";
pub const ASKS: &str = "/api/asks";
pub const JOBS: &str = "/api/jobs";
pub const JOB_ENDS: &str = "/api/jobs/end";

pub fn routes() -> Router<Arc<Hub>> {
    Router::new()
        .route(ALERTS, post(alert))
        .route(SHOWS, post(show))
        .route("/api/alerts/dismiss", post(dismiss_all))
        .route("/api/alerts/{id}/dismiss", post(dismiss))
        .route(ASKS, post(ask))
        .route(JOBS, post(update_job))
        .route(JOB_ENDS, post(end_job))
        .route("/api/quiet", post(quiet))
}

fn is_web(address: &str) -> bool {
    address.starts_with("https://") || address.starts_with("http://")
}

async fn alert(State(hub): State<Arc<Hub>>, Json(mut alert): Json<NewAlert>) -> Result<StatusCode, Failure> {
    if alert.url.as_deref().is_some_and(|url| !is_web(url)) {
        return Err(io::Error::other("bad_link").into());
    }
    alert.image = match alert.image {
        // Something out there failed: the alert matters more than its picture.
        Some(address) if is_web(&address) => copy_image(&address).await.inspect_err(|e| eprintln!("alert image: {e}")).ok(),
        Some(path) if is_image(&path).await => Some(path),
        Some(_) => return Err(io::Error::other("no_image").into()),
        None => None,
    };
    hub.update(|state| state.scripts.alert(random_hex(8), alert, epoch_secs()));
    Ok(StatusCode::NO_CONTENT)
}

/// The `$TMUX` and `$TMUX_PANE` of a script: they tell which conversation it runs in.
#[derive(Debug, Default, Deserialize, Serialize)]
pub struct Caller {
    #[serde(default)]
    pub tmux: String,
    #[serde(default)]
    pub pane: String,
}

impl Caller {
    fn session(&self, hub: &Hub) -> Option<String> {
        let pane = Pane::from_env(&self.tmux, &self.pane)?;
        hub.read(|state| state.session_in(&pane))
    }
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Show {
    pub show: String,
    pub text: String,
    #[serde(flatten)]
    pub caller: Caller,
}

/// The port in "http://localhost:5173/a".
fn local_port(address: &str) -> Option<u16> {
    address.strip_prefix("http://localhost:")?.split(['/', '?', '#']).next()?.parse().ok()
}

async fn show(State(hub): State<Arc<Hub>>, Json(wanted): Json<Show>) -> Result<StatusCode, Failure> {
    let Show { show, text, caller } = wanted;
    if show.starts_with('/') {
        if !tokio::fs::metadata(&show).await.is_ok_and(|file| file.is_file()) {
            return Err(io::Error::other("no_file").into());
        }
    } else {
        let port = local_port(&show).ok_or_else(|| io::Error::other("bad_link"))?;
        if !hub.previews.allows(port) {
            return Err(io::Error::other("port_not_allowed").into());
        }
        servers::connect(port).await.map_err(|_| io::Error::other("no_server"))?;
    }
    let is_user_here = Options::load().quiet_when_here && presence::is_in_use().await;
    let image = if is_image(&show).await { Some(show.clone()) } else { None };
    let session_id = caller.session(&hub);
    hub.update(|state| {
        let session = session_id.as_deref().and_then(|id| state.heading(id));
        let content = NewAlert {
            text,
            title: session.as_ref().map(|session| session.title.clone()),
            origin: session.as_ref().map(|session| session.project.clone()),
            is_silent: is_user_here || session.is_some_and(|session| session.is_muted),
            image,
            show: Some(show.clone()),
            session_id: session_id.clone(),
            ..NewAlert::default()
        };
        state.scripts.alert(random_hex(8), content, epoch_secs());
    });
    Ok(StatusCode::NO_CONTENT)
}

/// The path is read later from anywhere, so it must be a full one.
async fn is_image(path: &str) -> bool {
    path.starts_with('/') && matches!(files::read(FilePath::new("/"), path).await, Ok(Content::Image { .. }))
}

async fn copy_image(address: &str) -> io::Result<String> {
    let path = review_api::new_upload("aviso").await?.display().to_string();
    let limits = ["--max-time", "10", "--max-filesize", "20000000", "--proto", "=http,https", "--max-redirs", "5"];
    let status = Command::new("curl").args(["--silent", "--fail", "--location"]).args(limits)
        .args(["--output", &path, "--url", address]).status().await?;
    if status.success() && is_image(&path).await { Ok(path) } else { Err(io::Error::other("not copied")) }
}

async fn dismiss_all(State(hub): State<Arc<Hub>>) -> StatusCode {
    hub.update(|state| state.scripts.dismiss(None));
    StatusCode::NO_CONTENT
}

async fn dismiss(State(hub): State<Arc<Hub>>, Path(id): Path<String>) -> StatusCode {
    hub.update(|state| state.scripts.dismiss(Some(&id)));
    StatusCode::NO_CONTENT
}

async fn update_job(State(hub): State<Arc<Hub>>, Json(update): Json<JobUpdate>) -> StatusCode {
    hub.update(|state| state.scripts.update_job(update, epoch_secs()));
    StatusCode::NO_CONTENT
}

async fn end_job(State(hub): State<Arc<Hub>>, Json(end): Json<JobEnd>) -> StatusCode {
    hub.update(|state| state.scripts.end_job(random_hex(8), end, epoch_secs()));
    StatusCode::NO_CONTENT
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Question {
    pub text: String,
    pub options: Vec<String>,
    pub origin: Option<String>,
    #[serde(flatten)]
    pub caller: Caller,
}

/// Answers when the user does. The question goes away if the script does.
async fn ask(State(hub): State<Arc<Hub>>, Json(question): Json<Question>) -> Result<Json<Value>, Response> {
    let refused = |status: StatusCode, error: &str| (status, Json(json!({ "error": error }))).into_response();
    if question.text.trim().is_empty() {
        return Err(refused(StatusCode::UNPROCESSABLE_ENTITY, "empty_question"));
    }
    let id = random_hex(8);
    let session = question.caller.session(&hub);
    let answered = hub.update(|state| state.ask(&question, session, id.clone(), epoch_secs()));
    let _open = OpenRequest { hub, id };
    let answer = answered.await.map_err(|_withdrawn| refused(StatusCode::GONE, "withdrawn"))?;
    Ok(Json(json!({ "answer": answer["hookSpecificOutput"]["decision"]["updatedInput"]["answers"][&question.text] })))
}

#[derive(Deserialize)]
struct Quiet {
    is_quiet: bool,
}

async fn quiet(State(hub): State<Arc<Hub>>, Json(quiet): Json<Quiet>) -> Result<StatusCode, Response> {
    hub.set_quiet(quiet.is_quiet).map_err(|e| {
        (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))).into_response()
    })?;
    Ok(StatusCode::NO_CONTENT)
}
