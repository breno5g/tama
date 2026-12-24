//! `/hook` takes Claude Code events and is served on loopback only. `/api` is
//! for the phone and always requires the token: approving a command is running
//! it on this machine, and so is typing into a session. The rest is the page
//! that talks to it; it holds no secrets.

use std::convert::Infallible;
use std::fs;
use std::io;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::extract::{ConnectInfo, DefaultBodyLimit, Path, Request, State};
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::sse::{self, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::watch;
use tokio_stream::wrappers::WatchStream;
use tokio_stream::{Stream, StreamExt};

use crate::decision::{AnswerError, Decision};
use crate::devices::{Caller, Devices};
use crate::devices_api;
use crate::doctor;
use crate::live;
use crate::options::Options;
use crate::options_api;
use crate::page::page_file;
use crate::panes_api;
use crate::peer;
use crate::presence;
use crate::preview::Previews;
use crate::preview_api;
use crate::random_hex;
use crate::refusal::Refusal;
use crate::folders_api::{self, Tickets};
use crate::review_api;
use crate::saved;
use crate::scripts_api;
use crate::event::Event;
use crate::session_api;
use crate::state::{self, Status};
use crate::statusline;
use crate::pane::TypeError;
use crate::tmux::Terminal;
use crate::usage_api::{self, Spending};
use crate::views::Notices;

// Tool events carry whole file contents.
const HOOK_BODY_LIMIT_BYTES: usize = 64 * 1024 * 1024;
/// Each one wakes a sleeping phone.
const NOTICES_KEEP_ALIVE: Duration = Duration::from_secs(4 * 60);
const DEAD_SESSIONS_CHECK: Duration = Duration::from_secs(60);
const STOP_TIMEOUT: Duration = Duration::from_secs(4);

pub struct Hub {
    state: Mutex<state::State>,
    changed: watch::Sender<()>,
    pub devices: Arc<Devices>,
    quiet_mark: PathBuf,
    pub tickets: Tickets,
    pub previews: Arc<Previews>,
    pub spending: Spending,
    /// Two messages typed at once would mix.
    pub typing: tokio::sync::Mutex<()>,
    /// Held while the saved tmux is read, opened or replaced.
    pub restoring: tokio::sync::Mutex<()>,
}

impl Hub {
    /// `quiet_mark` is a file that exists while this computer is silenced.
    pub fn new(devices: Arc<Devices>, previews: Arc<Previews>, quiet_mark: PathBuf) -> Arc<Self> {
        let state = state::State::new(quiet_mark.exists());
        Arc::new(Hub { state: Mutex::new(state), quiet_mark, changed: watch::Sender::new(()), devices, previews, tickets: Default::default(), spending: Default::default(), typing: Default::default(), restoring: Default::default() })
    }

    pub fn read<T>(&self, look: impl FnOnce(&state::State) -> T) -> T {
        look(&self.state.lock().expect("hub state lock poisoned"))
    }

    /// The terminal of a session whose keyboard is free: while a request is
    /// open, keys would answer it.
    pub fn free_terminal(&self, session_id: &str) -> Result<Terminal, Refusal> {
        self.read(|state| {
            if state.is_waiting(session_id) {
                return Err(Refusal::Waiting);
            }
            state.terminal(session_id).cloned().ok_or(Refusal::NoTerminal)
        })
    }

    pub fn update<T>(&self, change: impl FnOnce(&mut state::State) -> T) -> T {
        let outcome = change(&mut self.state.lock().expect("hub state lock poisoned"));
        self.changed.send_replace(());
        outcome
    }

    pub fn set_quiet(&self, is_quiet: bool) -> io::Result<()> {
        if is_quiet {
            fs::write(&self.quiet_mark, "")?;
        } else if let Err(e) = fs::remove_file(&self.quiet_mark)
            && e.kind() != io::ErrorKind::NotFound
        {
            return Err(e);
        }
        self.update(|state| state.set_quiet(is_quiet, epoch_secs()));
        Ok(())
    }

    fn snapshot_event(&self) -> sse::Event {
        self.read(|state| sse::Event::default().json_data(state.snapshot()).expect("snapshot is plain JSON"))
    }
}

pub async fn drop_dead_sessions(hub: Arc<Hub>) {
    let mut checks = tokio::time::interval(DEAD_SESSIONS_CHECK);
    loop {
        checks.tick().await;
        hub.update(|state| {
            state.drop_dead_sessions();
            state.scripts.tidy(epoch_secs());
        });
    }
}

/// Withdraws the request when the hook goes away, answered or not: denying in
/// the terminal makes Claude Code kill the hook.
pub struct OpenRequest {
    pub hub: Arc<Hub>,
    pub id: String,
}

impl Drop for OpenRequest {
    fn drop(&mut self) {
        self.hub.update(|state| state.withdraw(&self.id));
    }
}

pub fn api_routes(hub: Arc<Hub>) -> Router {
    Router::new()
        .route("/api/events", get(events))
        .route("/api/notices", get(notices))
        .route("/api/requests/{id}", post(answer))
        .route("/api/sessions/{id}/chat", get(live::chat))
        .route("/api/sessions/{id}/image", get(live::image))
        .route("/api/sessions/{id}/pictures", get(live::pictures))
        .route("/api/sessions/{id}/agents", get(live::agents))
        .route("/api/sessions/{id}/agents/{agent}/chat", get(live::agent_chat))
        .route("/api/sessions/{id}/agents/{agent}/image", get(live::agent_image))
        .route("/api/sessions/{id}/message", post(send_message))
        .route("/api/sessions/{id}/stop", post(stop))
        .route("/api/sessions/{id}/send-now", post(send_now))
        .route("/api/sessions/{id}/mute", post(mute))
        .route("/api/sessions/{id}/archive", post(archive))
        .route("/api/sessions/{id}/screen", get(live::screen))
        .route("/api/sessions/{id}/history", get(live::history))
        .route("/api/sessions/{id}/keys", post(press_keys))
        .merge(panes_api::routes())
        .merge(review_api::routes())
        .merge(folders_api::routes())
        .merge(preview_api::routes())
        .merge(usage_api::routes())
        .merge(session_api::routes())
        .merge(options_api::routes())
        .merge(doctor::routes())
        .merge(saved::routes())
        .merge(devices_api::routes())
        .merge(scripts_api::routes())
        .route_layer(middleware::from_fn_with_state(hub.clone(), require_token))
        .route("/download/{ticket}", get(folders_api::download))
        .with_state(hub)
        .route("/", get(|| page_file(Path("index.html".into()))))
        .route("/{file}", get(page_file))
}

pub fn local_routes(hub: Arc<Hub>) -> Router {
    Router::new()
        .route("/hook", post(hook))
        .route(statusline::ROUTE, post(usage_api::learn_limits))
        .route_layer(middleware::from_fn(require_this_user))
        .layer(DefaultBodyLimit::max(HOOK_BODY_LIMIT_BYTES))
        .with_state(hub.clone())
        .merge(api_routes(hub))
}

async fn require_token(State(hub): State<Arc<Hub>>, mut request: Request, next: Next) -> Response {
    let sent = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok()?.strip_prefix("Bearer "))
        .unwrap_or_default();
    let Some(caller) = hub.devices.identify(sent) else { return StatusCode::UNAUTHORIZED.into_response() };
    let is_registering = request.method() == Method::POST && request.uri().path() == devices_api::DEVICES;
    if matches!(caller, Caller::Code(_)) && !is_registering {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let in_use = hub.devices.start_use(caller.clone());
    request.extensions_mut().insert(caller);
    next.run(request).await.map(|body| in_use.guard(body))
}

/// Other users of this computer could make up sessions and requests.
async fn require_this_user(ConnectInfo(peer): ConnectInfo<SocketAddr>, request: Request, next: Next) -> Response {
    if !peer::is_this_user(peer) {
        eprintln!("hook: refused, from another user of this computer");
        return StatusCode::FORBIDDEN.into_response();
    }
    next.run(request).await
}

/// `{}` means "no decision": the terminal prompt stays in charge.
async fn hook(State(hub): State<Arc<Hub>>, headers: HeaderMap, Json(event): Json<Event>) -> Json<Value> {
    let sent = |name: &str| headers.get(name).and_then(|value| value.to_str().ok()).unwrap_or_default();
    let terminal = Terminal::from_hook(sent("x-tmux"), sent("x-tmux-pane"), sent("x-claude-pid"));
    if event.is_display() {
        hub.state.lock().expect("hub state lock poisoned").apply(event, terminal, false, String::new(), epoch_secs());
        return Json(json!({}));
    }
    if event.ends_turn() {
        tokio::spawn(live::watch_suggestion(hub.clone(), event.session_id.clone()));
    }
    if event.is_resume() || (event.agent_id.is_none() && event.context_window.is_some()) {
        tokio::spawn(live::read_transcript(hub.clone(), event.session_id.clone()));
    }
    let options = Options::load();
    let is_user_here = event.ends_turn() && options.quiet_when_here && presence::is_in_use().await;
    let session = event.session_id.clone();
    let claude = sent("x-claude-pid").parse().ok();
    let is_nested = || !options.nested_agents && claude.is_some_and(peer::is_nested_claude);
    let starts_muted = hub.read(|state| state.status(&session).is_none()) && is_nested();
    let id = random_hex(8);
    let Some(decision) = hub.update(|state| {
        let decision = state.apply(event, terminal, is_user_here, id.clone(), epoch_secs());
        if starts_muted {
            state.mute(&session, true);
        }
        decision
    }) else {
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

/// Like `events`, for a phone in the pocket: silent unless something is worth
/// a notification.
async fn notices(State(hub): State<Arc<Hub>>, Extension(caller): Extension<Caller>) -> Sse<impl Stream<Item = Result<sse::Event, Infallible>>> {
    if let Err(e) = hub.devices.note_listener(&caller) {
        eprintln!("devices: {e}");
    }
    let mut sent = String::new();
    let notices = WatchStream::new(hub.changed.subscribe()).filter_map(move |()| {
        let since = hub.devices.hears_from(&caller);
        let latest = hub.read(|state| {
            let notices = since.map_or_else(Notices::default, |since| state.notices(since));
            serde_json::to_string(&notices).expect("notices are plain JSON")
        });
        if latest == sent {
            return None;
        }
        sent.clone_from(&latest);
        Some(Ok(sse::Event::default().data(latest)))
    });
    Sse::new(notices).keep_alive(KeepAlive::new().interval(NOTICES_KEEP_ALIVE))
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

/// Has Claude read what is queued without waiting for its turn, as Ctrl+X Ctrl+S does in the terminal.
async fn send_now(State(hub): State<Arc<Hub>>, Path(id): Path<String>) -> Result<StatusCode, Refusal> {
    // Finishes even if the phone disconnects: half of the shortcut would change what the next key means.
    let sending = tokio::spawn(async move {
        let _typing = hub.typing.lock().await;
        let terminal = hub.free_terminal(&id)?;
        if hub.read(|state| state.status(&id) != Some(Status::Working)) {
            return Err(Refusal::NotWorking);
        }
        // The shortcut would send it too.
        if !terminal.typed().await?.ok_or(TypeError::Dialog)?.is_empty() {
            return Err(Refusal::Draft);
        }
        terminal.press("C-x").await?;
        terminal.press("C-s").await?;
        Ok(())
    });
    sending.await.unwrap_or(Err(Refusal::Typing(TypeError::Unconfirmed)))?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Mute {
    is_muted: bool,
}

async fn mute(State(hub): State<Arc<Hub>>, Path(id): Path<String>, Json(mute): Json<Mute>) -> Result<StatusCode, Refusal> {
    let exists = hub.update(|state| state.mute(&id, mute.is_muted));
    if exists { Ok(StatusCode::NO_CONTENT) } else { Err(Refusal::NoSession) }
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Keys {
    Text(String),
    Key(String),
    Paste(String),
}

#[derive(Deserialize)]
struct Archive {
    is_archived: bool,
}

async fn archive(State(hub): State<Arc<Hub>>, Path(id): Path<String>, Json(archive): Json<Archive>) -> Result<StatusCode, Refusal> {
    let exists = hub.update(|state| state.archive(&id, archive.is_archived));
    if exists { Ok(StatusCode::NO_CONTENT) } else { Err(Refusal::NoSession) }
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
        Keys::Paste(text) => terminal.paste(&text).await?,
    }
    Ok(StatusCode::NO_CONTENT)
}

pub fn epoch_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs())
}
