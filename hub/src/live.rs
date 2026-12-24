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

use crate::http::Hub;
use crate::pane::TypeError;
use crate::refusal::Refusal;
use crate::screen::{Fit, Fitted, History, Screen};
use crate::state::Status;
use crate::transcript::{self, Chat, Entry};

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
    hub.read(|state| state.transcript_path(&id).filter(|path| path.exists()).cloned()).ok_or(Refusal::NoSession)?;
    Ok(updates(|sender| follow_chat(hub, id, position.after, sender)))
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

/// The hooks tell the size of the context, and the transcript how much is taken.
pub async fn measure_context(hub: Arc<Hub>, id: String) {
    // The transcript is written a moment after the hook runs.
    sleep(TRANSCRIPT_DELAY).await;
    let Some(path) = hub.read(|state| state.transcript_path(&id).cloned()) else { return };
    let reading = tokio::task::spawn_blocking(move || {
        transcript::read_context_used(&path).inspect_err(|e| eprintln!("context: {}: {e}", path.display()))
    });
    if let Ok(Ok(Some(tokens))) = reading.await {
        hub.update(|state| state.use_context(&id, tokens));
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

async fn follow_chat(hub: Arc<Hub>, id: String, mut after: Option<u64>, sender: Sender) {
    let mut is_first = true;
    // A page that comes back does not get the last message again: find it here.
    let mut last_message = if after.is_some() { saved_message(&hub, &id).await } else { String::new() };
    let mut shown_writing = None;
    while !sender.is_closed() {
        let Some((path, writing)) = hub.read(|state| Some((state.transcript_path(&id)?.clone(), state.writing(&id)))) else {
            return;
        };
        let Some(chat) = read_chat(path, after).await else { return };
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
    read_chat(path, None).await.and_then(|chat| last_text(&chat)).unwrap_or_default()
}

async fn read_chat(path: PathBuf, after: Option<u64>) -> Option<Chat> {
    let reading = tokio::task::spawn_blocking(move || {
        transcript::read_chat(&path, after).inspect_err(|e| eprintln!("chat: {}: {e}", path.display()))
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
