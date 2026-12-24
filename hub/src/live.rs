//! Streams a session to a client that is looking at it.

use std::convert::Infallible;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::response::sse::{Event, KeepAlive, KeepAliveStream, Sse};
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tokio::time::sleep;
use tokio_stream::wrappers::ReceiverStream;

use crate::agents::{self, Agent};
use crate::http::Hub;
use crate::pane::TypeError;
use crate::refusal::Refusal;
use crate::screen::{Fit, Fitted, History, Screen};
use crate::state::Status;
use crate::transcript::{self, Chat, Entry, Image, Pictured, Thread};

const CHAT_CHECK: Duration = Duration::from_millis(100);
const SCREEN_CHECK: Duration = Duration::from_millis(150);

const SUGGESTION_CHECK: Duration = Duration::from_millis(500);
/// Claude Code asks the model for the suggestion after the turn, or skips it.
const SUGGESTION_CHECKS: u32 = 40;

const TRANSCRIPT_DELAY: Duration = Duration::from_millis(500);

pub type Updates = Sse<KeepAliveStream<ReceiverStream<Result<Event, Infallible>>>>;
pub type Sender = mpsc::Sender<Result<Event, Infallible>>;

#[derive(Deserialize)]
pub struct ChatPosition {
    after: Option<u64>,
}

#[derive(Serialize)]
struct ChatUpdate {
    #[serde(flatten)]
    chat: transcript::Chat,
    /// The message being written, which is not in the transcript yet.
    writing: Option<String>,
}

pub async fn chat(
    State(hub): State<Arc<Hub>>,
    Path(id): Path<String>,
    Query(position): Query<ChatPosition>,
) -> Result<Updates, Refusal> {
    session_transcript(&hub, &id)?;
    Ok(updates(|sender| follow_chat(hub, id, None, position.after, sender)))
}

pub fn session_transcript(hub: &Hub, id: &str) -> Result<PathBuf, Refusal> {
    hub.read(|state| state.transcript_path(id).filter(|path| path.exists()).cloned()).ok_or(Refusal::NoSession)
}

fn agent_transcript(hub: &Hub, id: &str, agent: &str) -> Result<PathBuf, Refusal> {
    agents::transcript(&session_transcript(hub, id)?, agent).ok_or(Refusal::NoSession)
}

pub async fn agents(State(hub): State<Arc<Hub>>, Path(id): Path<String>) -> Result<Json<Vec<Agent>>, Refusal> {
    Ok(Json(agents::list(&session_transcript(&hub, &id)?)))
}

pub async fn agent_chat(
    State(hub): State<Arc<Hub>>,
    Path((id, agent)): Path<(String, String)>,
    Query(position): Query<ChatPosition>,
) -> Result<Updates, Refusal> {
    let path = agent_transcript(&hub, &id, &agent)?;
    Ok(updates(|sender| follow_chat(hub, id, Some(path), position.after, sender)))
}

/// The entries with pictures, of the whole conversation.
pub async fn pictures(State(hub): State<Arc<Hub>>, Path(id): Path<String>) -> Result<Json<Vec<Pictured>>, Refusal> {
    let path = session_transcript(&hub, &id)?;
    let reading = tokio::task::spawn_blocking(move || {
        transcript::read_pictured(&path).inspect_err(|e| eprintln!("pictures: {}: {e}", path.display()))
    });
    reading.await.ok().and_then(Result::ok).map(Json).ok_or(Refusal::NoSession)
}

#[derive(Deserialize)]
pub struct ImagePlace {
    at: u64,
    index: usize,
}

pub async fn image(
    State(hub): State<Arc<Hub>>,
    Path(id): Path<String>,
    Query(place): Query<ImagePlace>,
) -> Result<Json<Image>, Refusal> {
    read_image(session_transcript(&hub, &id)?, place).await
}

pub async fn agent_image(
    State(hub): State<Arc<Hub>>,
    Path((id, agent)): Path<(String, String)>,
    Query(place): Query<ImagePlace>,
) -> Result<Json<Image>, Refusal> {
    read_image(agent_transcript(&hub, &id, &agent)?, place).await
}

async fn read_image(path: PathBuf, place: ImagePlace) -> Result<Json<Image>, Refusal> {
    let reading = tokio::task::spawn_blocking(move || {
        transcript::read_image(&path, place.at, place.index).inspect_err(|e| eprintln!("image: {}: {e}", path.display()))
    });
    reading.await.ok().and_then(Result::ok).flatten().map(Json).ok_or(Refusal::NoImage)
}

/// Without both of them, the window keeps its size.
#[derive(Deserialize)]
pub struct Fitting {
    cols: Option<u32>,
    rows: Option<u32>,
}

impl Fitting {
    pub fn size(self) -> Option<Fit> {
        Some(Fit { cols: self.cols?, rows: self.rows? })
    }
}

#[derive(Deserialize)]
pub struct HistoryStart {
    pub from: Option<u64>,
}

pub async fn screen(
    State(hub): State<Arc<Hub>>,
    Path(id): Path<String>,
    Query(fitting): Query<Fitting>,
) -> Result<Updates, Refusal> {
    let terminal = hub.read(|state| state.terminal(&id).cloned()).ok_or(Refusal::NoTerminal)?;
    let fitted = match fitting.size() {
        Some(size) => Some(terminal.fit(size).await?),
        None => None,
    };
    let shown = terminal.screen().await?;
    Ok(follow_screen(shown, fitted, move || {
        let terminal = terminal.clone();
        async move { terminal.screen().await }
    }))
}

pub async fn history(
    State(hub): State<Arc<Hub>>,
    Path(id): Path<String>,
    Query(start): Query<HistoryStart>,
) -> Result<Json<History>, Refusal> {
    let terminal = hub.read(|state| state.terminal(&id).cloned()).ok_or(Refusal::NoTerminal)?;
    Ok(Json(terminal.history(start.from).await?))
}

/// The window keeps the size of `fitted` until the client leaves.
pub fn follow_screen<F>(first: Screen, fitted: Option<Fitted>, capture: impl Fn() -> F + Send + 'static) -> Updates
where
    F: Future<Output = Result<Screen, TypeError>> + Send,
{
    updates(|sender| async move {
        let _fitted = fitted;
        let mut shown = Screen::default();
        let mut latest = first;
        while send(&sender, &latest.update_from(&shown)).await {
            shown = latest;
            loop {
                sleep(SCREEN_CHECK).await;
                // The client asks again and is told why it ended.
                let Ok(captured) = capture().await else { return };
                if sender.is_closed() {
                    return;
                }
                if captured != shown {
                    latest = captured;
                    break;
                }
            }
        }
    })
}

/// The hooks tell the size of the context; how much is taken, and the title, are only in the transcript.
pub async fn read_transcript(hub: Arc<Hub>, id: String) {
    // The transcript is written a moment after the hook runs.
    sleep(TRANSCRIPT_DELAY).await;
    let Some(path) = hub.read(|state| state.transcript_path(&id).cloned()) else { return };
    let reading = tokio::task::spawn_blocking(move || {
        transcript::read_latest(&path).inspect_err(|e| eprintln!("transcript: {}: {e}", path.display()))
    });
    if let Ok(Ok(latest)) = reading.await {
        hub.update(|state| state.use_latest(&id, latest));
    }
}

/// No hook reports the suggestion: it is only on the screen.
pub async fn watch_suggestion(hub: Arc<Hub>, id: String) {
    for _ in 0..SUGGESTION_CHECKS {
        // First, so that the end of the turn is recorded.
        sleep(SUGGESTION_CHECK).await;
        let Some(terminal) = hub.read(|state| {
            state.status(&id).filter(|status| *status == Status::Done).and_then(|_| state.terminal(&id).cloned())
        }) else {
            return;
        };
        if let Ok(Some(suggestion)) = terminal.suggestion().await {
            return hub.update(|state| state.suggest(&id, suggestion));
        }
    }
}

pub fn updates<F: Future<Output = ()> + Send + 'static>(follow: impl FnOnce(Sender) -> F) -> Updates {
    let (sender, receiver) = mpsc::channel(1);
    tokio::spawn(follow(sender));
    Sse::new(ReceiverStream::new(receiver)).keep_alive(KeepAlive::default())
}

pub async fn send(sender: &Sender, update: &impl Serialize) -> bool {
    let event = Event::default().json_data(update).expect("updates are plain JSON");
    sender.send(Ok(event)).await.is_ok()
}

/// The conversation of the session or, with `agent`, the one in that file.
async fn follow_chat(hub: Arc<Hub>, id: String, agent: Option<PathBuf>, mut after: Option<u64>, sender: Sender) {
    let thread = if agent.is_some() { Thread::Agent } else { Thread::Main };
    let mut is_first = true;
    // A page that comes back does not get the last message again: find it here.
    let mut last_message = if after.is_some() && agent.is_none() { saved_message(&hub, &id).await } else { String::new() };
    let mut shown_writing = None;
    while !sender.is_closed() {
        let Some((path, writing)) = hub.read(|state| Some((state.transcript_path(&id)?.clone(), state.writing(&id)))) else {
            return;
        };
        let (path, writing) = agent.clone().map_or((path, writing), |path| (path, None));
        let Some(chat) = read_chat(path, thread, after).await else { return };
        after = Some(chat.next);
        if let Some(text) = last_text(&chat) {
            last_message = text;
        }
        let writing = writing.filter(|writing| !is_written(writing, &last_message));
        if is_first || !chat.entries.is_empty() || writing != shown_writing {
            shown_writing.clone_from(&writing);
            if !send(&sender, &ChatUpdate { chat, writing }).await {
                return;
            }
        }
        is_first = false;
        sleep(CHAT_CHECK).await;
    }
}

async fn saved_message(hub: &Hub, id: &str) -> String {
    let Some(path) = hub.read(|state| state.transcript_path(id).cloned()) else { return String::new() };
    read_chat(path, Thread::Main, None).await.and_then(|chat| last_text(&chat)).unwrap_or_default()
}

async fn read_chat(path: PathBuf, thread: Thread, after: Option<u64>) -> Option<Chat> {
    let reading = tokio::task::spawn_blocking(move || {
        transcript::read_chat(&path, thread, after).inspect_err(|e| eprintln!("chat: {}: {e}", path.display()))
    });
    reading.await.ok()?.ok()
}

fn last_text(chat: &Chat) -> Option<String> {
    chat.entries.iter().rev().find_map(Entry::assistant_text).map(Into::into)
}

/// The transcript and the display hooks race: the last lines may arrive after
/// the message was saved.
fn is_written(writing: &str, last_message: &str) -> bool {
    last_message.starts_with(writing.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn does_not_repeat_a_saved_message() {
        assert!(is_written("Done.\n", "Done."));
        assert!(is_written("One\n", "One\nTwo"), "its last lines are still on the way");
        assert!(!is_written("One\nTwo\n", "Before"));
    }
}
