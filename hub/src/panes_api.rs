//! The user's tmux over HTTP: see every pane, type in it, open and close.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::time::sleep;

use crate::http::{Hub, Keys};
use crate::live::{self, Fitting, HistoryStart, Updates};
use crate::pane::{self, Arrange, Pane, Program};
use crate::refusal::Refusal;
use crate::screen::{self, Fitted, History};

const PANES_CHECK: Duration = Duration::from_secs(1);

pub fn routes() -> Router<Arc<Hub>> {
    Router::new()
        .route("/api/panes", get(panes).post(open))
        .route("/api/panes/{id}/screen", get(screen))
        .route("/api/panes/{id}/history", get(history))
        .route("/api/panes/{id}/keys", post(press_keys))
        .route("/api/panes/{id}/peek", get(peek))
        .route("/api/clipboard", get(copies))
        .route("/api/panes/{id}/close", post(close))
        .route("/api/panes/{id}/arrange", post(arrange))
        .route("/api/projects", get(projects))
}

async fn panes(State(hub): State<Arc<Hub>>) -> Updates {
    live::updates(|sender| async move {
        let mut shown = None;
        while !sender.is_closed() {
            let latest = pane::list(|pane| hub.read(|state| state.session_in(pane))).await;
            if shown.as_ref() != Some(&latest) {
                if !live::send(&sender, &latest).await {
                    return;
                }
                shown = Some(latest);
            }
            sleep(PANES_CHECK).await;
        }
    })
}

async fn screen(Path(id): Path<u32>, Query(fitting): Query<Fitting>) -> Result<Updates, Refusal> {
    let pane = Pane::of_user(id);
    let fitted = match fitting.size() {
        Some(size) => Some(Fitted::new(pane.clone(), size).await?),
        None => None,
    };
    let (_, shown) = pane.capture().await?;
    Ok(live::follow_screen(shown, fitted, move || {
        let pane = pane.clone();
        async move { Ok(pane.capture().await?.1) }
    }))
}

async fn history(Path(id): Path<u32>, Query(start): Query<HistoryStart>) -> Result<Json<History>, Refusal> {
    Ok(Json(screen::history(&Pane::of_user(id), start.from).await?))
}

/// Unlike in a Claude session, anything may be running there: the user is
/// looking at the screen, and whoever has the token can already run commands.
async fn press_keys(State(hub): State<Arc<Hub>>, Path(id): Path<u32>, Json(keys): Json<Keys>) -> Result<StatusCode, Refusal> {
    let pane = Pane::of_user(id);
    let _typing = hub.typing.lock().await;
    match keys {
        Keys::Text(text) => pane.type_text(&text).await?,
        Keys::Key(key) => pane.press(&key).await?,
        Keys::Paste(text) => pane.paste(&text).await?,
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn peek(Path(id): Path<u32>) -> Result<Json<Value>, Refusal> {
    Ok(Json(json!({ "text": Pane::of_user(id).peek().await? })))
}

/// What is copied in tmux from now on.
async fn copies() -> Updates {
    live::updates(|sender| async move {
        let mut known = pane::copies().await;
        while !sender.is_closed() {
            sleep(PANES_CHECK).await;
            let latest = pane::copies().await;
            if let Some(copy) = latest.first().filter(|copy| !known.contains(copy))
                && let Some(text) = pane::copied(&copy.1).await
                && !live::send(&sender, &json!({ "text": text })).await
            {
                return;
            }
            known = latest;
        }
    })
}

async fn close(Path(id): Path<u32>) -> Result<StatusCode, Refusal> {
    Pane::of_user(id).close().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn arrange(State(hub): State<Arc<Hub>>, Path(id): Path<u32>, Json(change): Json<Arrange>) -> Result<StatusCode, Refusal> {
    let _typing = hub.typing.lock().await;
    Pane::of_user(id).arrange(change).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct NewPane {
    cwd: PathBuf,
    /// The tmux session it goes to.
    session: Option<String>,
    program: Program,
}

async fn open(Json(new): Json<NewPane>) -> Result<Json<Value>, Refusal> {
    let cwd = match (new.cwd.strip_prefix("~"), std::env::home_dir()) {
        (Ok(rest), Some(home)) => home.join(rest),
        _ => new.cwd,
    };
    if !cwd.is_absolute() || !cwd.is_dir() {
        return Err(Refusal::NoFolder);
    }
    let id = pane::open(&cwd, new.program, new.session.as_deref()).await.map_err(|e| {
        eprintln!("open a pane in {}: {e}", cwd.display());
        Refusal::NoTmux
    })?;
    Ok(Json(json!({ "id": id })))
}

async fn projects() -> Json<Vec<PathBuf>> {
    let reading = tokio::task::spawn_blocking(|| pane::projects().inspect_err(|e| eprintln!("projects: {e}")));
    Json(reading.await.ok().and_then(Result::ok).unwrap_or_default())
}
