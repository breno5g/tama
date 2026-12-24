//! What Claude spends, the limits of the plan and the state of this computer.

use std::io;
use std::sync::{Arc, Mutex};

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;

use crate::health::{self, Health};
use crate::http::{Hub, epoch_secs};
use crate::review_api::Failure;
use crate::setup;
use crate::statusline::Limits;
use crate::usage::{Ledger, MAX_DAYS, Usage};

#[derive(Default)]
pub struct Spending {
    ledger: Arc<Mutex<Ledger>>,
    limits: Mutex<Limits>,
}

pub fn routes() -> Router<Arc<Hub>> {
    Router::new().route("/api/usage", get(usage)).route("/api/limits", get(limits)).route("/api/health", get(measure))
}

#[derive(Deserialize)]
struct Period {
    days: u64,
    /// How far the phone's clock is ahead of UTC.
    offset_secs: i64,
}

async fn usage(State(hub): State<Arc<Hub>>, Query(period): Query<Period>) -> Result<Json<Usage>, Failure> {
    let projects = setup::claude_dir()?.join("projects");
    let ledger = hub.spending.ledger.clone();
    let reading = tokio::task::spawn_blocking(move || {
        let mut ledger = ledger.lock().expect("ledger lock poisoned");
        ledger.update(&projects);
        ledger.usage(period.days.min(MAX_DAYS), period.offset_secs, epoch_secs())
    });
    Ok(Json(reading.await.map_err(io::Error::other)?))
}

async fn limits(State(hub): State<Arc<Hub>>) -> Json<Limits> {
    Json(hub.spending.limits.lock().expect("limits lock poisoned").current(epoch_secs()))
}

/// Outside `/api`: comes from the status line, like the hooks.
pub async fn learn_limits(State(hub): State<Arc<Hub>>, Json(told): Json<Limits>) -> StatusCode {
    hub.spending.limits.lock().expect("limits lock poisoned").merge(told);
    StatusCode::NO_CONTENT
}

async fn measure() -> Result<Json<Health>, Failure> {
    Ok(Json(health::measure().await?))
}
