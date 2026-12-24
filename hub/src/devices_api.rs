//! Pairing, listing and cutting off devices.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use qrcode::QrCode;
use qrcode::render::svg;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::devices::{Caller, DeviceView};
use crate::http::Hub;

pub const DEVICES: &str = "/api/devices";

pub fn routes() -> Router<Arc<Hub>> {
    Router::new()
        .route(DEVICES, get(list).post(register))
        .route("/api/devices/{id}/revoke", post(revoke))
        .route("/api/devices/{id}/notices", post(set_notices))
        .route("/api/pairings", post(new_code))
}

#[derive(Deserialize)]
struct Registration {
    name: String,
}

fn failed(error: &std::io::Error) -> Response {
    (StatusCode::UNPROCESSABLE_ENTITY, Json(json!({ "error": error.to_string() }))).into_response()
}

async fn list(State(hub): State<Arc<Hub>>, Extension(caller): Extension<Caller>) -> Json<Vec<DeviceView>> {
    Json(hub.devices.list(&caller))
}

async fn register(
    State(hub): State<Arc<Hub>>,
    Extension(caller): Extension<Caller>,
    Json(registration): Json<Registration>,
) -> Result<Json<Value>, Response> {
    let token = hub.devices.register(&caller, &registration.name).map_err(|e| failed(&e))?;
    Ok(Json(json!({ "token": token })))
}

async fn revoke(State(hub): State<Arc<Hub>>, Path(id): Path<String>) -> Result<StatusCode, Response> {
    let is_known = hub.devices.revoke(&id).map_err(|e| failed(&e))?;
    Ok(if is_known { StatusCode::NO_CONTENT } else { StatusCode::NOT_FOUND })
}

#[derive(Deserialize)]
struct Switch {
    is_on: bool,
}

async fn set_notices(State(hub): State<Arc<Hub>>, Path(id): Path<String>, Json(switch): Json<Switch>) -> Result<StatusCode, Response> {
    let is_known = hub.devices.set_notices(&id, switch.is_on).map_err(|e| failed(&e))?;
    // Its open connection looks again.
    hub.update(|_| ());
    Ok(if is_known { StatusCode::NO_CONTENT } else { StatusCode::NOT_FOUND })
}

async fn new_code(State(hub): State<Arc<Hub>>) -> Json<Value> {
    let code = hub.devices.new_code();
    // The page may be open at localhost, which means nothing to another device.
    let link = match crate::tailscale_ip().await {
        Ok(ip) => Some(format!("http://{ip}:{}/#{code}", hub.previews.hub_port)),
        Err(e) => {
            eprintln!("no address for a pairing code: {e}");
            None
        }
    };
    Json(json!({ "code": code, "link": link, "qr": link.as_deref().map(qr_svg) }))
}

fn qr_svg(link: &str) -> String {
    QrCode::new(link).expect("a link fits in a QR code").render::<svg::Color>().build()
}
