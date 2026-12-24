//! This computer's files over HTTP.

use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::folders::{self, Folder};
use crate::http::Hub;
use crate::random_hex;
use crate::review_api::Failure;

const TICKET_TTL: Duration = Duration::from_secs(5 * 60);

/// Links that download one path without the token, for a while: Android's own
/// downloader, and the browser's, cannot send it.
#[derive(Default)]
pub struct Tickets(Mutex<HashMap<String, (PathBuf, Instant)>>);

impl Tickets {
    fn issue(&self, path: PathBuf) -> String {
        let ticket = random_hex(32);
        let mut tickets = self.0.lock().expect("no panics while held");
        tickets.retain(|_, (_, at)| at.elapsed() < TICKET_TTL);
        tickets.insert(ticket.clone(), (path, Instant::now()));
        ticket
    }

    /// Works more than once: the app's page asks first, and then the downloader.
    fn path(&self, ticket: &str) -> Option<PathBuf> {
        let tickets = self.0.lock().expect("no panics while held");
        tickets.get(ticket).filter(|(_, at)| at.elapsed() < TICKET_TTL).map(|(path, _)| path.clone())
    }
}

pub fn routes() -> Router<Arc<Hub>> {
    Router::new()
        .route("/api/folders", get(list))
        .route("/api/folders/files", post(receive).layer(DefaultBodyLimit::disable()))
        .route("/api/files/rename", post(rename))
        .route("/api/downloads", post(ticket))
}

#[derive(Deserialize)]
struct Place {
    path: PathBuf,
}

async fn list(Query(place): Query<Place>) -> Result<Json<Folder>, Failure> {
    let listing = tokio::task::spawn_blocking(move || folders::list(&place.path));
    Ok(Json(listing.await.map_err(io::Error::other)??))
}

#[derive(Deserialize)]
struct Named {
    path: PathBuf,
    name: String,
}

async fn receive(Query(new): Query<Named>, content: Body) -> Result<Json<Value>, Failure> {
    Ok(Json(json!({ "path": folders::receive(&new.path, &new.name, content).await? })))
}

async fn rename(Json(to): Json<Named>) -> Result<StatusCode, Failure> {
    folders::rename(&to.path, &to.name)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn ticket(State(hub): State<Arc<Hub>>, Json(place): Json<Place>) -> Result<Json<Value>, Failure> {
    let path = folders::full_path(&place.path)?;
    Ok(Json(json!({ "url": format!("/download/{}", hub.tickets.issue(path)) })))
}

pub async fn download(State(hub): State<Arc<Hub>>, Path(ticket): Path<String>) -> Result<Response, Failure> {
    let path = hub.tickets.path(&ticket).ok_or_else(|| io::Error::other("old_link"))?;
    let (name, body) = folders::send(&path).await?;
    let headers = [
        (header::CONTENT_TYPE, "application/octet-stream".to_string()),
        (header::CONTENT_DISPOSITION, format!("attachment; filename*=UTF-8''{}", percent_encoded(&name))),
        (header::CACHE_CONTROL, "no-store".to_string()),
    ];
    Ok((headers, body).into_response())
}

fn percent_encoded(name: &str) -> String {
    let is_plain = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_');
    name.bytes().map(|byte| if is_plain(byte) { char::from(byte).to_string() } else { format!("%{byte:02X}") }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ticket_opens_only_its_file() {
        let tickets = Tickets::default();
        let ticket = tickets.issue("/work/a".into());
        assert_eq!(tickets.path(&ticket), Some("/work/a".into()));
        assert_eq!(tickets.path("other"), None);
        assert_eq!(percent_encoded("ação 1.txt"), "a%C3%A7%C3%A3o%201.txt");
    }
}
