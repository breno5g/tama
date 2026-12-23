//! `/hook` takes Claude Code events and is served on loopback only. `/api` is
//! for the phone and always requires the token: approving a command is running
//! it on this machine, and so is typing into a session. The rest is the page
//! that talks to it; it holds no secrets.

use std::convert::Infallible;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::extract::{DefaultBodyLimit, Path, Query, Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::sse::{self, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::watch;
use tokio_stream::wrappers::WatchStream;
use tokio_stream::{Stream, StreamExt};

use crate::decision::{AnswerError, Decision};
use crate::page::page_file;
use crate::random_hex;
use crate::state::{self, Event, Status};
use crate::tmux::{Terminal, TypeError};
use crate::transcript;

// Tool events carry whole file contents.
const HOOK_BODY_LIMIT_BYTES: usize = 64 * 1024 * 1024;
const STOP_TIMEOUT: Duration = Duration::from_secs(4);

pub struct Hub {
    state: Mutex<state::State>,
    changed: watch::Sender<()>,
    token: String,
    /// Two messages typed at once would mix.
    typing: tokio::sync::Mutex<()>,
}

impl Hub {
    pub fn new(token: String) -> Arc<Self> {
        Arc::new(Hub { state: Mutex::default(), changed: watch::Sender::new(()), token, typing: Default::default() })
    }

    fn read<T>(&self, look: impl FnOnce(&state::State) -> T) -> T {
        look(&self.state.lock().expect("hub state lock poisoned"))
    }

    /// The terminal of a session whose keyboard is free: while a request is
    /// open, keys would answer it.
    fn free_terminal(&self, session_id: &str) -> Result<Terminal, Refusal> {
        self.read(|state| {
            if state.is_waiting(session_id) {
                return Err(Refusal::Waiting);
            }
            state.terminal(session_id).cloned().ok_or(Refusal::NoTerminal)
        })
    }

    fn update<T>(&self, change: impl FnOnce(&mut state::State) -> T) -> T {
        let outcome = change(&mut self.state.lock().expect("hub state lock poisoned"));
        self.changed.send_replace(());
        outcome
    }

    fn snapshot_event(&self) -> sse::Event {
        self.read(|state| sse::Event::default().json_data(state.snapshot()).expect("snapshot is plain JSON"))
    }
}

/// Why nothing was typed, or why it is not certain that it worked.
enum Refusal {
    NoSession,
    NoTerminal,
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
            Refusal::NoTerminal => (StatusCode::CONFLICT, "no_terminal"),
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

/// Withdraws the request when the hook goes away, answered or not: denying in
/// the terminal makes Claude Code kill the hook.
struct OpenRequest {
    hub: Arc<Hub>,
    id: String,
}

impl Drop for OpenRequest {
    fn drop(&mut self) {
        self.hub.update(|state| state.withdraw(&self.id));
    }
}

pub fn api_routes(hub: Arc<Hub>) -> Router {
    Router::new()
        .route("/api/events", get(events))
        .route("/api/requests/{id}", post(answer))
        .route("/api/sessions/{id}/chat", get(chat))
        .route("/api/sessions/{id}/message", post(send_message))
        .route("/api/sessions/{id}/stop", post(stop))
        .route("/api/sessions/{id}/screen", get(screen))
        .route("/api/sessions/{id}/keys", post(press_keys))
        .route_layer(middleware::from_fn_with_state(hub.clone(), require_token))
        .with_state(hub)
        .route("/", get(|| page_file(Path("index.html".into()))))
        .route("/{file}", get(page_file))
}

pub fn local_routes(hub: Arc<Hub>) -> Router {
    Router::new()
        .route("/hook", post(hook))
        .layer(DefaultBodyLimit::max(HOOK_BODY_LIMIT_BYTES))
        .with_state(hub.clone())
        .merge(api_routes(hub))
}

async fn require_token(State(hub): State<Arc<Hub>>, request: Request, next: Next) -> Response {
    let sent = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok()?.strip_prefix("Bearer "))
        .unwrap_or_default();
    if !is_same_secret(sent, &hub.token) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    next.run(request).await
}

// Constant time, so the response does not reveal how much of a guess matched.
fn is_same_secret(sent: &str, expected: &str) -> bool {
    sent.len() == expected.len()
        && sent.bytes().zip(expected.bytes()).fold(0, |diff, (a, b)| diff | (a ^ b)) == 0
}

/// `{}` means "no decision": the terminal prompt stays in charge.
async fn hook(State(hub): State<Arc<Hub>>, headers: HeaderMap, Json(event): Json<Event>) -> Json<Value> {
    let sent = |name: &str| headers.get(name).and_then(|value| value.to_str().ok()).unwrap_or_default();
    let terminal = Terminal::from_hook(sent("x-tmux"), sent("x-tmux-pane"), sent("x-claude-pid"));
    let id = random_hex(8);
    let Some(decision) = hub.update(|state| state.apply(event, terminal, id.clone(), epoch_secs())) else {
        return Json(json!({}));
    };
    let _open = OpenRequest { hub, id };
    Json(decision.await.unwrap_or_else(|_withdrawn| json!({})))
}

/// Every message is the full state, so a phone that reconnects is up to date.
async fn events(State(hub): State<Arc<Hub>>) -> Sse<impl Stream<Item = Result<sse::Event, Infallible>>> {
    let changes = WatchStream::new(hub.changed.subscribe());
    Sse::new(changes.map(move |()| Ok(hub.snapshot_event()))).keep_alive(KeepAlive::default())
}

async fn answer(State(hub): State<Arc<Hub>>, Path(id): Path<String>, Json(decision): Json<Decision>) -> Response {
    match hub.update(|state| state.answer(&id, decision)) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(AnswerError::Gone) => (StatusCode::GONE, Json(json!({ "error": "already answered" }))).into_response(),
        Err(AnswerError::Invalid(reason)) => {
            (StatusCode::UNPROCESSABLE_ENTITY, Json(json!({ "error": reason }))).into_response()
        }
    }
}

#[derive(Deserialize)]
struct ChatPosition {
    after: Option<u64>,
}

async fn chat(
    State(hub): State<Arc<Hub>>,
    Path(id): Path<String>,
    Query(position): Query<ChatPosition>,
) -> Result<Json<transcript::Chat>, Refusal> {
    let path = hub.read(|state| state.transcript_path(&id).cloned()).ok_or(Refusal::NoSession)?;
    let chat = tokio::task::spawn_blocking(move || {
        transcript::read_chat(&path, position.after).inspect_err(|e| eprintln!("chat: {}: {e}", path.display()))
    });
    chat.await.ok().and_then(Result::ok).map(Json).ok_or(Refusal::NoSession)
}

#[derive(Deserialize)]
struct Message {
    text: String,
}

async fn send_message(
    State(hub): State<Arc<Hub>>,
    Path(id): Path<String>,
    Json(message): Json<Message>,
) -> Result<StatusCode, Refusal> {
    // Finishes even if the phone disconnects: a message is never left half typed.
    let sending = tokio::spawn(async move {
        let _typing = hub.typing.lock().await;
        hub.free_terminal(&id)?.send_message(&message.text).await.map_err(Refusal::from)
    });
    sending.await.unwrap_or(Err(Refusal::Typing(TypeError::Unconfirmed)))?;
    Ok(StatusCode::NO_CONTENT)
}

async fn stop(State(hub): State<Arc<Hub>>, Path(id): Path<String>) -> Result<StatusCode, Refusal> {
    let is_working = || hub.read(|state| state.status(&id) == Some(Status::Working));
    let mut changes = hub.changed.subscribe();
    {
        let _typing = hub.typing.lock().await;
        let terminal = hub.free_terminal(&id)?;
        // With no turn to stop, Escape means something else.
        if !is_working() {
            return Err(Refusal::NotWorking);
        }
        terminal.press("Escape").await?;
    }
    let stopped = async {
        while is_working() && changes.changed().await.is_ok() {}
    };
    tokio::time::timeout(STOP_TIMEOUT, stopped).await.map_err(|_| Refusal::StillWorking)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn screen(State(hub): State<Arc<Hub>>, Path(id): Path<String>) -> Result<String, Refusal> {
    let terminal = hub.read(|state| state.terminal(&id).cloned()).ok_or(Refusal::NoTerminal)?;
    Ok(terminal.screen().await?)
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Keys {
    Text(String),
    Key(String),
}

/// Unlike a message, keys may answer a dialog: the user is looking at the screen.
async fn press_keys(
    State(hub): State<Arc<Hub>>,
    Path(id): Path<String>,
    Json(keys): Json<Keys>,
) -> Result<StatusCode, Refusal> {
    let terminal = hub.read(|state| state.terminal(&id).cloned()).ok_or(Refusal::NoTerminal)?;
    let _typing = hub.typing.lock().await;
    match keys {
        Keys::Text(text) => terminal.type_text(&text).await?,
        Keys::Key(key) => terminal.press(&key).await?,
    }
    Ok(StatusCode::NO_CONTENT)
}

fn epoch_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_secrets() {
        assert!(is_same_secret("abc", "abc"));
        for wrong in ["", "ab", "abd", "abcd"] {
            assert!(!is_same_secret(wrong, "abc"));
        }
    }
}
