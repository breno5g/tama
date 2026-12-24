//! Says what works, what does not, and how to fix it.

use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use serde::Serialize;
use tokio::net::TcpStream;
use tokio::process::Command;

use crate::cli::{Hub, list_devices};
use crate::devices::SHARED;
use crate::{http, presence, service, setup, tailscale_ip};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(2);

enum Outcome {
    Works(String),
    /// The rest works without it.
    Optional(String),
    Broken { problem: String, fix: &'static str },
}

use Outcome::{Broken, Optional, Works};

fn broken(problem: impl Into<String>, fix: &'static str) -> Outcome {
    Broken { problem: problem.into(), fix }
}

/// Each check, with the name the page knows it by.
async fn checks(hub: Hub) -> [(&'static str, Outcome); 9] {
    [
        ("curl", program("curl", "the hooks call the hub with it; install curl").await),
        ("tmux", program("tmux", "needed to write to sessions; install tmux").await),
        ("git", program("git", "needed to review code; install git").await),
        ("service", service_check(hub.port)),
        ("hooks", hooks(hub.port)),
        ("hub", answers(hub).await),
        ("tailscale", tailscale(hub.port).await),
        ("devices", paired(hub).await),
        ("presence", idle().await),
    ]
}

pub fn routes() -> Router<Arc<http::Hub>> {
    Router::new().route("/api/doctor", get(show))
}

#[derive(Serialize)]
struct Check {
    name: &'static str,
    status: &'static str,
}

/// Only how each went: the page says it in its own language.
async fn show(State(hub): State<Arc<http::Hub>>) -> Json<Vec<Check>> {
    let checks = checks(Hub { port: hub.previews.hub_port }).await;
    let status = |outcome: &Outcome| match outcome {
        Works(_) => "works",
        Optional(_) => "optional",
        Broken { .. } => "broken",
    };
    Json(checks.iter().map(|(name, outcome)| Check { name, status: status(outcome) }).collect())
}

/// Fails when something is broken.
pub async fn run(hub: Hub) -> io::Result<()> {
    let mut problems = 0;
    for (_, check) in checks(hub).await {
        match check {
            Works(what) => println!("ok       {what}"),
            Optional(what) => println!("note     {what}"),
            Broken { problem, fix } => {
                problems += 1;
                println!("problem  {problem}\n         {fix}");
            }
        }
    }
    if problems == 0 { Ok(()) } else { Err(io::Error::other(format!("{problems} to fix"))) }
}

async fn program(name: &str, fix: &'static str) -> Outcome {
    // tmux has no --version.
    let version = Command::new(name).arg(if name == "tmux" { "-V" } else { "--version" }).output().await;
    match version {
        Ok(output) => Works(String::from_utf8_lossy(&output.stdout).split(" (").next().unwrap_or(name).trim().into()),
        Err(_) => broken(format!("{name} not found"), fix),
    }
}

fn service_check(port: u16) -> Outcome {
    if !service::is_active() {
        return broken("the service is not running", "tama-hub service install");
    }
    if service::is_outdated(port) {
        return broken("the service runs another version, or on another port", "tama-hub service install");
    }
    Works(format!("the service runs this version, on port {port}"))
}

fn hooks(port: u16) -> Outcome {
    match setup::is_current(port) {
        Ok(true) => Works("Claude Code has the hooks".into()),
        Ok(false) => broken("Claude Code's settings lack hooks, or have old ones", "tama-hub setup, then restart the open sessions"),
        Err(e) => broken(format!("Claude Code's settings cannot be read: {e}"), "fix the file by hand"),
    }
}

async fn answers(hub: Hub) -> Outcome {
    match hub.get("/api/projects").await {
        Ok(_) => Works("the hub answers".into()),
        Err(e) => broken(e.to_string(), "journalctl --user -u tama-hub shows why"),
    }
}

async fn tailscale(port: u16) -> Outcome {
    let ip: Ipv4Addr = match tailscale_ip().await {
        Ok(ip) => ip,
        Err(e) => return broken(format!("Tailscale: {e}"), "install it, then: tailscale up"),
    };
    let connecting = TcpStream::connect(SocketAddr::new(IpAddr::V4(ip), port));
    match tokio::time::timeout(CONNECT_TIMEOUT, connecting).await {
        Ok(Ok(_)) => Works(format!("phones reach it at {ip}:{port}, through Tailscale")),
        _ => broken(format!("the hub is not listening at {ip}:{port}"), "wait 10 seconds; if it stays, tama-hub service install"),
    }
}

async fn paired(hub: Hub) -> Outcome {
    let Ok(devices) = list_devices(hub).await else { return Optional("paired devices unknown: the hub does not answer".into()) };
    let is_device = |device: &&serde_json::Value| device["id"] != SHARED;
    let connected = devices.iter().filter(|device| device["is_connected"] == true).count();
    match devices.iter().filter(is_device).count() {
        0 if connected == 0 => broken("no device is paired", "tama-hub pair"),
        paired => Works(format!("{paired} paired devices, {connected} connected now")),
    }
}

async fn idle() -> Outcome {
    if presence::is_known().await {
        Works("knows when you are at this computer, and then does not announce finished turns".into())
    } else {
        Optional("cannot tell when you are at this computer (GNOME only): every finished turn is announced".into())
    }
}
