//! This computer's files over HTTP.

use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{AppendHeaders, IntoResponse, Response};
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

    /// Works more than once: the app's page asks first, and then the downloader. A
    /// video asks for more as it plays, so each use counts the time again.
    fn path(&self, ticket: &str) -> Option<PathBuf> {
        let mut tickets = self.0.lock().expect("no panics while held");
        let (path, at) = tickets.get_mut(ticket).filter(|(_, at)| at.elapsed() < TICKET_TTL)?;
        *at = Instant::now();
        Some(path.clone())
    }
}

pub fn routes() -> Router<Arc<Hub>> {
    Router::new()
        .route("/api/folders", get(list))
        .route("/api/folders/files", post(receive).layer(DefaultBodyLimit::disable()))
        .route("/api/files/rename", post(rename))
        .route("/api/files/trash", post(trash))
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

async fn trash(Json(place): Json<Place>) -> Result<StatusCode, Failure> {
    folders::trash(&place.path).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn ticket(State(hub): State<Arc<Hub>>, Json(place): Json<Place>) -> Result<Json<Value>, Failure> {
    let path = folders::full_path(&place.path)?;
    Ok(Json(json!({ "url": format!("/download/{}", hub.tickets.issue(path)) })))
}

pub async fn download(State(hub): State<Arc<Hub>>, Path(ticket): Path<String>, asked: HeaderMap) -> Result<Response, Failure> {
    let path = hub.tickets.path(&ticket).ok_or_else(|| io::Error::other("old_link"))?;
    let size = folders::file_size(&path).await;
    // Without this a video cannot jump ahead.
    if let Some((size, range)) = size.zip(asked.get(header::RANGE).and_then(|range| range.to_str().ok()))
        && let Some((start, end)) = parse_range(range, size)
    {
        let body = folders::part(&path, start, end + 1 - start).await?;
        let headers = [
            (header::CONTENT_TYPE, "application/octet-stream".to_string()),
            (header::CONTENT_RANGE, format!("bytes {start}-{end}/{size}")),
            (header::CONTENT_LENGTH, (end + 1 - start).to_string()),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ];
        return Ok((StatusCode::PARTIAL_CONTENT, headers, body).into_response());
    }
    let (name, body) = folders::send(&path).await?;
    let headers = [
        (header::CONTENT_TYPE, "application/octet-stream".to_string()),
        (header::CONTENT_DISPOSITION, format!("attachment; filename*=UTF-8''{}", percent_encoded(&name))),
        (header::CACHE_CONTROL, "no-store".to_string()),
    ];
    let accepts = size.map(|_| [(header::ACCEPT_RANGES, "bytes")]);
    Ok((headers, accepts.map(AppendHeaders), body).into_response())
}

/// The first and the last byte of "bytes=0-99", "bytes=100-" or "bytes=-50". Any other gets the whole file.
fn parse_range(range: &str, size: u64) -> Option<(u64, u64)> {
    let (start, end) = range.strip_prefix("bytes=")?.split_once('-')?;
    let last = size.checked_sub(1)?;
    let (start, end) = match (start, end) {
        ("", length) => (size.saturating_sub(length.parse().ok()?), last),
        (start, "") => (start.parse().ok()?, last),
        (start, end) => (start.parse().ok()?, end.parse::<u64>().ok()?.min(last)),
    };
    (start <= end).then_some((start, end))
}

fn percent_encoded(name: &str) -> String {
    let is_plain = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_');
    name.bytes().map(|byte| if is_plain(byte) { char::from(byte).to_string() } else { format!("%{byte:02X}") }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_part_was_asked() {
        let ranges = ["bytes=0-9", "bytes=90-", "bytes=-5", "bytes=50-500", "bytes=100-", "bytes=9-1", "bytes=0-1,5-6", "x"];
        let parsed = ranges.map(|range| parse_range(range, 100));
        assert_eq!(parsed, [Some((0, 9)), Some((90, 99)), Some((95, 99)), Some((50, 99)), None, None, None, None]);
        assert_eq!(parse_range("bytes=0-", 0), None);
    }

    #[test]
    fn a_ticket_opens_only_its_file() {
        let tickets = Tickets::default();
        let ticket = tickets.issue("/work/a".into());
        assert_eq!(tickets.path(&ticket), Some("/work/a".into()));
        assert_eq!(tickets.path("other"), None);
        assert_eq!(percent_encoded("ação 1.txt"), "a%C3%A7%C3%A3o%201.txt");
    }
}
