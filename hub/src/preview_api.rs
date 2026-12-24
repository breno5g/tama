//! This computer's web servers over HTTP: find, show and stop.

use std::io;
use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::devices::Caller;
use crate::http::Hub;
use crate::preview::Ports;
use crate::review_api::Failure;
use crate::servers;

pub const PORTS: &str = "/api/preview-ports";

pub fn routes() -> Router<Arc<Hub>> {
    Router::new()
        .route("/api/servers", get(list))
        .route("/api/servers/stop", post(stop))
        .route("/api/previews", post(open))
        .route(PORTS, get(ports).post(limit))
}

async fn list(State(hub): State<Arc<Hub>>) -> Json<Value> {
    let servers = servers::list(|port| hub.previews.allows(port)).await;
    Json(json!({ "ports": hub.previews.ports().to_string(), "servers": servers }))
}

#[derive(Deserialize)]
struct Running {
    port: u16,
    pid: u32,
}

async fn stop(Json(server): Json<Running>) -> Result<StatusCode, Failure> {
    servers::stop(server.port, server.pid).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Target {
    port: u16,
    /// The page to open there.
    path: Option<String>,
}

async fn open(State(hub): State<Arc<Hub>>, Extension(caller): Extension<Caller>, Json(target): Json<Target>) -> Result<Json<Value>, Failure> {
    Ok(Json(json!({ "url": hub.previews.open(target.port, target.path.unwrap_or_else(|| "/".into()), caller).await? })))
}

#[derive(Deserialize, Serialize)]
pub struct Limit {
    pub ports: String,
}

async fn ports(State(hub): State<Arc<Hub>>) -> Json<Limit> {
    Json(Limit { ports: hub.previews.ports().to_string() })
}

async fn limit(State(hub): State<Arc<Hub>>, Json(limit): Json<Limit>) -> Result<StatusCode, Failure> {
    hub.previews.limit(Ports::parse(&limit.ports).ok_or_else(|| io::Error::other("not a list of ports"))?)?;
    Ok(StatusCode::NO_CONTENT)
}
