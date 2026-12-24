//! Reviewing the work over HTTP: git changes, and files to and from the phone.

use std::collections::{HashMap, HashSet};
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::task::JoinSet;

use crate::files::{self, Content};
use crate::git::{self, Area, Branch, Changes, Commit, Diff, Head, OldEntry, PullRequest, Repository, Sync};
use crate::http::Hub;
use crate::random_hex;

const UPLOAD_LIMIT_BYTES: usize = 30 * 1024 * 1024;
const UPLOAD_TTL: Duration = Duration::from_secs(7 * 24 * 60 * 60);
const NAME_CHARS: usize = 80;

pub fn routes() -> Router<Arc<Hub>> {
    Router::new()
        .route("/api/git/changes", get(changes))
        .route("/api/git/heads", get(heads))
        .route("/api/git/diff", get(diff))
        .route("/api/git/stage", post(stage))
        .route("/api/git/commits", get(commits))
        .route("/api/git/commit", get(commit))
        .route("/api/git/branches", get(branches))
        .route("/api/git/pulls", get(pulls))
        .route("/api/git/sync", post(sync))
        .route("/api/git/worktrees", post(worktree))
        .route("/api/git/tree", get(tree))
        .route("/api/git/file", get(old_file))
        .route("/api/files", get(file))
        .route("/api/files/pdf", get(pdf_page))
        .route("/api/uploads", post(upload).layer(DefaultBodyLimit::max(UPLOAD_LIMIT_BYTES)))
}

/// What git, or the disk, said.
pub struct Failure(io::Error);

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Failure(error)
    }
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        let message = self.0.to_string();
        let says = |text: &str| message.contains(text);
        let error = if says("not a git repository") {
            "no_repository"
        } else if says("[rejected]") || says("Not possible to fast-forward") {
            "diverged"
        } else {
            &message
        };
        (StatusCode::UNPROCESSABLE_ENTITY, Json(json!({ "error": error }))).into_response()
    }
}

#[derive(Deserialize)]
struct Folder {
    dir: PathBuf,
}

#[derive(Deserialize)]
struct ChangedFile {
    dir: PathBuf,
    path: String,
    area: Area,
}

#[derive(Deserialize)]
struct Staging {
    dir: PathBuf,
    path: String,
    is_staged: bool,
}

#[derive(Deserialize)]
struct OneCommit {
    dir: PathBuf,
    hash: String,
}

async fn changes(Query(folder): Query<Folder>) -> Result<Json<Changes>, Failure> {
    Ok(Json(Repository::containing(&folder.dir).await?.changes().await?))
}

/// The folders of the sessions that are repositories, each with its branch.
async fn heads(State(hub): State<Arc<Hub>>) -> Json<HashMap<PathBuf, Head>> {
    let folders: HashSet<PathBuf> = hub.read(|state| state.snapshot().sessions.iter().map(|session| session.cwd.into()).collect());
    let mut asking = JoinSet::new();
    for folder in folders {
        asking.spawn(async move { Some((folder.clone(), git::head(&folder).await.ok()?)) });
    }
    Json(asking.join_all().await.into_iter().flatten().collect())
}

async fn diff(Query(file): Query<ChangedFile>) -> Result<Json<Diff>, Failure> {
    Ok(Json(Repository::containing(&file.dir).await?.diff(&file.path, file.area).await?))
}

async fn stage(Json(staging): Json<Staging>) -> Result<StatusCode, Failure> {
    Repository::containing(&staging.dir).await?.stage(&staging.path, staging.is_staged).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct CommitSearch {
    dir: PathBuf,
    #[serde(default)]
    text: String,
    #[serde(default)]
    skip: u32,
}

async fn commits(Query(search): Query<CommitSearch>) -> Result<Json<Vec<Commit>>, Failure> {
    Ok(Json(Repository::containing(&search.dir).await?.commits(&search.text, search.skip).await?))
}

async fn branches(Query(folder): Query<Folder>) -> Result<Json<Vec<Branch>>, Failure> {
    Ok(Json(Repository::containing(&folder.dir).await?.branches().await?))
}

async fn pulls(Query(folder): Query<Folder>) -> Result<Json<Vec<PullRequest>>, Failure> {
    Ok(Json(Repository::containing(&folder.dir).await?.pull_requests().await?))
}

#[derive(Deserialize)]
struct Syncing {
    dir: PathBuf,
    action: Sync,
}

async fn sync(Json(syncing): Json<Syncing>) -> Result<StatusCode, Failure> {
    Repository::containing(&syncing.dir).await?.sync(syncing.action).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct NewWorktree {
    dir: PathBuf,
    branch: String,
}

async fn worktree(Json(new): Json<NewWorktree>) -> Result<Json<Value>, Failure> {
    Ok(Json(json!({ "path": Repository::containing(&new.dir).await?.add_worktree(&new.branch).await? })))
}

async fn commit(Query(commit): Query<OneCommit>) -> Result<Json<Diff>, Failure> {
    Ok(Json(Repository::containing(&commit.dir).await?.commit_diff(&commit.hash).await?))
}

#[derive(Deserialize)]
struct Mentioned {
    dir: PathBuf,
    path: String,
}

async fn file(Query(mentioned): Query<Mentioned>) -> Result<Response, Failure> {
    Ok(answer(files::read(&mentioned.dir, &mentioned.path).await?))
}

#[derive(Deserialize)]
struct OldPath {
    dir: PathBuf,
    hash: String,
    path: String,
}

async fn tree(Query(old): Query<OldPath>) -> Result<Json<Vec<OldEntry>>, Failure> {
    Ok(Json(Repository::containing(&old.dir).await?.tree(&old.hash, &old.path).await?))
}

async fn old_file(Query(old): Query<OldPath>) -> Result<Response, Failure> {
    Ok(answer(files::read_old(&old.dir, &old.hash, &old.path).await?))
}

#[derive(Deserialize)]
struct PdfPage {
    path: PathBuf,
    page: u32,
}

async fn pdf_page(Query(pdf): Query<PdfPage>) -> Result<Response, Failure> {
    Ok(([(header::CONTENT_TYPE, "image/png")], files::pdf_page(&pdf.path, pdf.page).await?).into_response())
}

fn answer(content: Content) -> Response {
    match content {
        Content::Text { path, text, is_clipped } => {
            Json(json!({ "path": path, "text": text, "is_clipped": is_clipped })).into_response()
        }
        Content::Image { kind, bytes } => ([(header::CONTENT_TYPE, kind)], bytes).into_response(),
        Content::Media { path, kind } => Json(json!({ "path": path, "media": kind })).into_response(),
        Content::Pdf { path, pages } => Json(json!({ "path": path, "pages": pages })).into_response(),
    }
}

#[derive(Deserialize)]
struct Upload {
    name: String,
}

/// Keeps the file on this computer and returns where, for Claude to read it.
async fn upload(Query(upload): Query<Upload>, content: Bytes) -> Result<Json<Value>, Failure> {
    let path = new_upload(&upload.name).await?;
    tokio::fs::write(&path, content).await?;
    Ok(Json(json!({ "path": path })))
}

/// Where to write a file that is only needed for some days.
pub async fn new_upload(name: &str) -> io::Result<PathBuf> {
    let folder = uploads_dir()?.join(random_hex(4));
    tokio::fs::create_dir_all(&folder).await?;
    Ok(folder.join(safe_name(name)))
}

fn uploads_dir() -> io::Result<PathBuf> {
    let home = std::env::home_dir().ok_or_else(|| io::Error::other("no home directory"))?;
    Ok(home.join(".cache/tama-hub/uploads"))
}

/// The path goes into a prompt as "@path": no spaces, and nothing that leaves the folder.
fn safe_name(name: &str) -> String {
    let is_plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_');
    let plain: Vec<char> = name.chars().map(|c| if is_plain(c) { c } else { '_' }).collect();
    // The end, so that the extension stays.
    let end: String = plain[plain.len().saturating_sub(NAME_CHARS)..].iter().collect();
    let name = end.trim_start_matches('.');
    if name.is_empty() { "arquivo".into() } else { name.into() }
}

/// Deletes what was sent more than a week ago.
pub fn drop_old_uploads() {
    let is_old = |folder: &std::fs::DirEntry| {
        let sent_at = folder.metadata().and_then(|folder| folder.modified()).ok();
        sent_at.and_then(|at| at.elapsed().ok()).is_some_and(|age| age > UPLOAD_TTL)
    };
    let folders = uploads_dir().and_then(std::fs::read_dir).into_iter().flatten().flatten();
    for folder in folders.filter(is_old) {
        if let Err(e) = std::fs::remove_dir_all(folder.path()) {
            eprintln!("old upload {}: {e}", folder.path().display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_names_safe() {
        assert_eq!(safe_name("foto da tela (1).png"), "foto_da_tela__1_.png");
        assert_eq!(safe_name("../../.bashrc"), "_.._.bashrc");
        assert_eq!(safe_name("..."), "arquivo");
        assert!(safe_name(&format!("{}.png", "x".repeat(200))).ends_with("x.png"));
    }
}
