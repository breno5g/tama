//! Remembers how the user's tmux was, to open it again after the computer restarts.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};

use crate::cli::data_dir;
use crate::http::{Hub, epoch_secs};
use crate::pane::{self, Pane};
use crate::refusal::Refusal;

const SAVE_EVERY: Duration = Duration::from_secs(30);
/// A tmux that lived less than this does not take the place of one still waiting to be opened again.
const BRIEF_SECS: u64 = 10 * 60;
const FIELDS: &str = "#{pid}\t#{start_time}\t#{session_id}\t#{session_name}\t#{window_index}\t#{automatic-rename}\t#{window_name}\t#{window_layout}\t#{window_width}\t#{window_height}\t#{window_active}\t#{pane_active}\t#{pane_current_command}\t#{pane_id}\t#{pane_current_path}";

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
struct SavedPane {
    id: String,
    cwd: PathBuf,
    is_active: bool,
    is_claude: bool,
    /// Its conversation, once a hook told it.
    conversation: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
struct Window {
    index: u32,
    /// None when tmux names it by itself.
    name: Option<String>,
    layout: String,
    size: (u32, u32),
    is_active: bool,
    panes: Vec<SavedPane>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
struct Session {
    id: String,
    name: String,
    windows: Vec<Window>,
}

/// All that one tmux server had, from its start to its end.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
struct Server {
    pid: u32,
    started_at: u64,
    seen_at: u64,
    sessions: Vec<Session>,
}

#[derive(Debug, Default, PartialEq, Deserialize, Serialize)]
struct Saved {
    current: Option<Server>,
    /// One that ended and was not opened again.
    ended: Option<Server>,
}

impl Server {
    fn is(&self, other: &Server) -> bool {
        (self.pid, self.started_at) == (other.pid, other.started_at)
    }

    fn panes(&self) -> impl Iterator<Item = &SavedPane> {
        self.sessions.iter().flat_map(|session| &session.windows).flat_map(|window| &window.panes)
    }
}

impl Saved {
    fn load(path: &Path) -> io::Result<Self> {
        match fs::read(path) {
            Ok(content) => serde_json::from_slice(&content).map_err(io::Error::other),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Saved::default()),
            Err(e) => Err(e),
        }
    }

    /// Whole or not at all: the computer may turn off at any moment.
    fn store(&self, path: &Path) -> io::Result<()> {
        let staged = path.with_extension("part");
        fs::write(&staged, serde_json::to_vec(self)?)?;
        fs::File::open(&staged)?.sync_all()?;
        fs::rename(staged, path)
    }

    /// Takes in what tmux has now; without a server, nothing changes.
    fn learn(&mut self, live: Option<Server>) {
        let Some(mut live) = live else { return };
        match self.current.take() {
            Some(known) if known.is(&live) => keep_conversations(&known, &mut live),
            Some(gone) => {
                let is_brief = gone.seen_at.saturating_sub(gone.started_at) < BRIEF_SECS;
                if self.ended.is_none() || !is_brief {
                    self.ended = Some(gone);
                }
            }
            None => {}
        }
        self.current = Some(live);
    }

    /// What can be opened again.
    fn lost(&self, live: Option<&Server>) -> Option<&Server> {
        let gone = self.current.as_ref().filter(|known| !live.is_some_and(|live| known.is(live)));
        gone.or(self.ended.as_ref())
    }
}

/// The hub forgets which conversation runs where when it restarts, until the next hook.
fn keep_conversations(known: &Server, live: &mut Server) {
    let panes = live.sessions.iter_mut().flat_map(|session| &mut session.windows).flat_map(|window| &mut window.panes);
    for pane in panes.filter(|pane| pane.is_claude && pane.conversation.is_none()) {
        pane.conversation = known.panes().find(|before| before.id == pane.id).and_then(|before| before.conversation.clone());
    }
}

fn parse(listing: &str, now: u64, conversation_in: impl Fn(&str) -> Option<String>) -> Option<Server> {
    let mut server: Option<Server> = None;
    for line in listing.lines() {
        // The folder goes last, since only it may have a tab.
        let [pid, started_at, session_id, session, index, is_auto, name, layout, width, height, is_window, is_pane, command, id, cwd] =
            line.splitn(15, '\t').collect::<Vec<_>>()[..]
        else {
            continue;
        };
        let (Ok(pid), Ok(started_at), Ok(index), Ok(width), Ok(height)) = (pid.parse(), started_at.parse(), index.parse(), width.parse(), height.parse()) else {
            continue;
        };
        let sessions = &mut server.get_or_insert(Server { pid, started_at, seen_at: now, sessions: Vec::new() }).sessions;
        if sessions.last().is_none_or(|last| last.id != session_id) {
            sessions.push(Session { id: session_id.into(), name: session.into(), windows: Vec::new() });
        }
        let windows = &mut sessions.last_mut()?.windows;
        if windows.last().is_none_or(|last| last.index != index) {
            let name = (is_auto != "1").then(|| name.to_string());
            windows.push(Window { index, name, layout: layout.into(), size: (width, height), is_active: is_window == "1", panes: Vec::new() });
        }
        let conversation = conversation_in(id);
        let is_claude = command == "claude" || conversation.is_some();
        windows.last_mut()?.panes.push(SavedPane { id: id.into(), cwd: cwd.into(), is_active: is_pane == "1", is_claude, conversation });
    }
    server
}

async fn live(hub: &Hub) -> Option<Server> {
    let listing = pane::user_tmux(&["list-panes", "-a", "-F", FIELDS]).await.ok()?;
    let conversation_in = |id: &str| hub.read(|state| state.session_in(&Pane::new(&pane::user_socket(), id)?));
    parse(&listing, epoch_secs(), conversation_in)
}

fn file() -> io::Result<PathBuf> {
    Ok(data_dir()?.join("hub-tmux.json"))
}

pub async fn save_often(hub: Arc<Hub>) {
    let mut checks = tokio::time::interval(SAVE_EVERY);
    loop {
        checks.tick().await;
        if let Err(e) = learn(&hub).await {
            eprintln!("save the tmux layout: {e}");
        }
    }
}

async fn learn(hub: &Hub) -> io::Result<()> {
    // Not while it is being opened again.
    let _restoring = hub.restoring.lock().await;
    let path = file()?;
    let mut saved = Saved::load(&path)?;
    saved.learn(live(hub).await);
    saved.store(&path)
}

pub fn routes() -> Router<Arc<Hub>> {
    Router::new()
        .route("/api/saved-tmux", get(show))
        .route("/api/saved-tmux/restore", post(restore))
        .route("/api/saved-tmux/forget", post(forget))
}

#[derive(Debug, PartialEq, Serialize)]
struct Summary {
    seen_at: u64,
    sessions: Vec<String>,
    windows: usize,
    conversations: usize,
}

fn failed(what: &str) -> impl Fn(io::Error) -> Refusal {
    move |e| {
        eprintln!("{what}: {e}");
        Refusal::NoTmux
    }
}

async fn show(State(hub): State<Arc<Hub>>) -> Result<Json<Option<Summary>>, Refusal> {
    let saved = file().and_then(|path| Saved::load(&path)).map_err(failed("read the saved tmux"))?;
    let live = live(&hub).await;
    Ok(Json(saved.lost(live.as_ref()).map(|server| Summary {
        seen_at: server.seen_at,
        sessions: server.sessions.iter().map(|session| session.name.clone()).collect(),
        windows: server.sessions.iter().map(|session| session.windows.len()).sum(),
        conversations: server.panes().filter(|pane| pane.is_claude).count(),
    })))
}

/// Forgets what was lost, and leaves what is open now.
async fn take_lost(hub: &Hub) -> io::Result<Option<Server>> {
    let path = file()?;
    let saved = Saved::load(&path)?;
    let live = live(hub).await;
    let lost = saved.lost(live.as_ref()).cloned();
    Saved { current: live, ended: None }.store(&path)?;
    Ok(lost)
}

async fn forget(State(hub): State<Arc<Hub>>) -> Result<StatusCode, Refusal> {
    let _restoring = hub.restoring.lock().await;
    take_lost(&hub).await.map_err(failed("forget the saved tmux"))?;
    Ok(StatusCode::NO_CONTENT)
}

async fn restore(State(hub): State<Arc<Hub>>) -> Result<StatusCode, Refusal> {
    // Twice at once would open everything twice.
    let _restoring = hub.restoring.lock().await;
    let Some(lost) = take_lost(&hub).await.map_err(failed("read the saved tmux"))? else { return Ok(StatusCode::NO_CONTENT) };
    let mut open: HashSet<String> = hub.read(|state| state.snapshot().sessions.iter().map(|session| session.id.to_string()).collect());
    let mut opened = 0;
    for session in &lost.sessions {
        match open_session(session, &mut open).await {
            Ok(()) => opened += 1,
            Err(e) => eprintln!("open the saved session {}: {e}", session.name),
        }
    }
    if opened == 0 && !lost.sessions.is_empty() {
        // Still there to try again.
        let kept = Saved { current: live(&hub).await, ended: Some(lost) };
        file().and_then(|path| kept.store(&path)).map_err(failed("keep the saved tmux"))?;
        return Err(Refusal::NoTmux);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// The name, or the next free one: another session may have taken it.
fn free_name(name: &str, taken: &HashSet<String>) -> String {
    std::iter::once(name.to_string()).chain((2..).map(|number| format!("{name}-{number}"))).find(|name| !taken.contains(name)).expect("numbers do not end")
}

/// What to type to go on with a conversation. Without knowing which one, Claude Code asks.
fn resume(pane: &SavedPane, open: &mut HashSet<String>) -> Option<String> {
    if !pane.is_claude {
        return None;
    }
    let Some(id) = &pane.conversation else { return Some("claude --resume".into()) };
    let is_plain = !id.starts_with('-') && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    (is_plain && open.insert(id.clone())).then(|| format!("claude --resume {id}"))
}

async fn open_session(session: &Session, open: &mut HashSet<String>) -> io::Result<()> {
    let taken = pane::user_tmux(&["list-sessions", "-F", "#{session_name}"]).await.unwrap_or_default();
    let name = free_name(&session.name, &taken.lines().map(str::to_string).collect());
    let home = std::env::home_dir().unwrap_or_else(|| "/".into());
    let folder = |pane: &SavedPane| if pane.cwd.is_dir() { pane.cwd.clone() } else { home.clone() };
    let mut session_id = None;
    let mut shown = None;
    for window in &session.windows {
        let Some((first, others)) = window.panes.split_first() else { continue };
        let first_pane = match &session_id {
            None => {
                let pane = pane::new_session(Some(&name), window.size, &folder(first)).await?;
                let place = pane::user_tmux(&["display-message", "-p", "-t", &pane, "#{session_id} #{window_index}"]).await?;
                let (id, index) = place.trim().split_once(' ').ok_or_else(|| io::Error::other("tmux did not say where it opened"))?;
                let id = id.to_string();
                if index != window.index.to_string()
                    && let Err(e) = pane::user_tmux(&["move-window", "-s", &pane, "-t", &format!("{id}:{}", window.index)]).await
                {
                    eprintln!("window {}: {e}", window.index);
                }
                session_id = Some(id);
                pane
            }
            Some(id) => {
                let place = format!("{id}:{}", window.index);
                pane::user_tmux(&["new-window", "-d", "-P", "-F", "#{pane_id}", "-t", &place, "-c", &folder(first).to_string_lossy()]).await?.trim().to_string()
            }
        };
        let mut panes = vec![first_pane.clone()];
        for other in others {
            let last = panes.last().unwrap_or(&first_pane).clone();
            // Evened out each time, so that the next one fits.
            let id = pane::user_tmux(&["split-window", "-d", "-P", "-F", "#{pane_id}", "-t", &last, "-c", &folder(other).to_string_lossy()]).await?;
            panes.push(id.trim().into());
            pane::user_tmux(&["select-layout", "-t", &first_pane, "tiled"]).await?;
        }
        if let Err(e) = pane::user_tmux(&["select-layout", "-t", &first_pane, &window.layout]).await {
            // Another version of tmux may write layouts in another way; the panes stay as they are.
            eprintln!("layout of window {}: {e}", window.index);
        }
        if let Some(name) = &window.name {
            pane::user_tmux(&["rename-window", "-t", &first_pane, "--", &pane::literal(name).unwrap_or_else(|_| "janela".into())]).await?;
        }
        for (pane, id) in window.panes.iter().zip(&panes) {
            if pane.is_active {
                pane::user_tmux(&["select-pane", "-t", id]).await?;
            }
            if let Some(command) = resume(pane, open) {
                let pane = Pane::new(&pane::user_socket(), id).ok_or_else(|| io::Error::other("tmux gave no pane"))?;
                pane.run(&command).await?;
            }
        }
        if window.is_active {
            shown = Some(first_pane);
        }
    }
    if let Some(pane) = shown {
        pane::user_tmux(&["select-window", "-t", &pane]).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTING: &str = "9\t100\t$0\twork\t1\t0\tapi\tL1\t80\t24\t1\t0\tzsh\t%1\t/a\n9\t100\t$0\twork\t1\t0\tapi\tL1\t80\t24\t1\t1\tclaude\t%2\t/b\tc\n9\t100\t$0\twork\t3\t1\tWindow\tL2\t80\t24\t0\t1\tclaude\t%3\t/d\n9\t100\t$1\tother\t1\t1\tWindow\tL3\t80\t24\t1\t1\tvim\t%4\t/e";

    fn server(pid: u32, started_at: u64, seen_at: u64) -> Server {
        Server { pid, started_at, seen_at, sessions: Vec::new() }
    }

    #[test]
    fn reads_what_tmux_has() {
        let server = parse(LISTING, 200, |id| (id == "%2").then(|| "c1".into())).unwrap();
        let [work, other] = &server.sessions[..] else { panic!("{server:?}") };
        assert_eq!((work.name.as_str(), work.windows.len(), work.windows[0].panes.len(), other.windows.len()), ("work", 2, 2, 1));
        assert_eq!((work.windows[0].name.as_deref(), work.windows[1].name.as_deref()), (Some("api"), None));
        assert_eq!(work.windows[0].panes[1].cwd, Path::new("/b\tc"));
        let claudes: Vec<_> = server.panes().filter(|pane| pane.is_claude).map(|pane| pane.conversation.as_deref()).collect();
        assert_eq!(claudes, [Some("c1"), None]);
        assert_eq!(parse("", 1, |_| None), None);
    }

    #[test]
    fn offers_only_a_server_that_ended() {
        let mut saved = Saved::default();
        saved.learn(Some(server(1, 0, 5_000)));
        assert_eq!(saved.lost(Some(&server(1, 0, 5_030))), None);
        saved.learn(None);
        assert_eq!(saved.lost(None).unwrap().pid, 1, "no tmux at all");
        assert_eq!(saved.lost(Some(&server(2, 6_000, 6_000))).unwrap().pid, 1, "before the new one is learnt");
        saved.learn(Some(server(2, 6_000, 6_060)));
        assert_eq!(saved.lost(Some(&server(2, 6_000, 6_060))).unwrap().pid, 1);
        saved.learn(Some(server(3, 7_000, 9_000)));
        assert_eq!(saved.ended.as_ref().unwrap().pid, 1, "a brief one is not worth more");
        saved.learn(Some(server(4, 9_100, 9_100)));
        assert_eq!(saved.ended.unwrap().pid, 3);
    }

    #[test]
    fn keeps_conversations_when_the_hub_restarts() {
        let mut saved = Saved::default();
        saved.learn(parse(LISTING, 200, |id| (id == "%2").then(|| "c1".into())));
        saved.learn(parse(LISTING, 230, |_| None));
        assert_eq!(saved.current.unwrap().panes().find_map(|pane| pane.conversation.clone()).as_deref(), Some("c1"));
    }

    #[test]
    fn resumes_each_conversation_once() {
        let pane = |is_claude, conversation: Option<&str>| SavedPane { id: "%1".into(), cwd: "/".into(), is_active: true, is_claude, conversation: conversation.map(Into::into) };
        let mut open = HashSet::from(["b-2".to_string()]);
        assert_eq!(resume(&pane(true, Some("a-1")), &mut open).as_deref(), Some("claude --resume a-1"));
        assert_eq!(resume(&pane(true, None), &mut open).as_deref(), Some("claude --resume"));
        for refused in [pane(true, Some("a-1")), pane(true, Some("b-2")), pane(true, Some("x; rm")), pane(true, Some("--x")), pane(false, None)] {
            assert_eq!(resume(&refused, &mut open), None);
        }
        assert_eq!(free_name("0", &HashSet::from(["0".into(), "0-2".into()])), "0-3");
    }
}
