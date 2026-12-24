//! The options over HTTP, and the work they turn on.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;

use crate::git::{Repository, Sync};
use crate::http::Hub;
use crate::options::Options;
use crate::review_api::Failure;

const FETCH_CHECK: Duration = Duration::from_secs(60);

pub fn routes() -> Router<Arc<Hub>> {
    Router::new().route("/api/options", get(show).post(set))
}

async fn show() -> Json<Options> {
    Json(Options::load())
}

#[derive(Deserialize)]
struct Change {
    name: String,
    value: serde_json::Value,
}

async fn set(Json(change): Json<Change>) -> Result<Json<Options>, Failure> {
    Ok(Json(Options::set(&change.name, &change.value.to_string())?))
}

/// Keeps the "to receive" count of the open projects true, if the user wants.
pub async fn fetch_often(hub: Arc<Hub>) {
    let mut fetched_at = Instant::now();
    let mut checks = tokio::time::interval(FETCH_CHECK);
    loop {
        checks.tick().await;
        let every = Duration::from_secs(u64::from(Options::load().fetch_minutes) * 60);
        if every.is_zero() || fetched_at.elapsed() < every {
            continue;
        }
        fetched_at = Instant::now();
        let folders: HashSet<String> = hub.read(|state| state.snapshot().sessions.iter().map(|session| session.cwd.to_string()).collect());
        for folder in folders {
            // Without a repository, a remote or the network there is no news.
            if let Ok(repository) = Repository::containing(folder.as_ref()).await {
                let _ = repository.sync(Sync::Fetch).await;
            }
        }
    }
}
