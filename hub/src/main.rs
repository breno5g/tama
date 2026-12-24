mod agents;
mod decision;
mod event;
mod files;
mod git;
mod http;
mod live;
mod page;
mod pane;
mod panes_api;
mod presence;
mod refusal;
mod review_api;
mod screen;
mod service;
mod setup;
mod state;
mod tmux;
mod transcript;
mod views;

use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, SocketAddr};
use std::os::unix::fs::OpenOptionsExt;
use std::sync::Arc;
use std::time::Duration;

use qrcode::QrCode;
use qrcode::render::unicode;
use tokio::net::TcpListener;
use tokio::process::Command;

use http::Hub;

const DEFAULT_PORT: u16 = 8263; // the TUI's HTTP server owns 8262
const TAILSCALE_RETRY: Duration = Duration::from_secs(10);
const USAGE: &str = "usage: tama-hub                     run the hub
       tama-hub setup               add its hooks to Claude Code
       tama-hub uninstall           remove its hooks from Claude Code
       tama-hub service install     run it in the background, at every login
       tama-hub service uninstall   stop doing that
       tama-hub pair                show the QR code that opens it on the phone
       tama-hub token               print the API token";

pub fn random_hex(bytes: usize) -> String {
    let mut random = vec![0; bytes];
    fs::File::open("/dev/urandom")
        .and_then(|mut source| source.read_exact(&mut random))
        .expect("/dev/urandom is readable");
    random.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn load_or_create_token() -> io::Result<String> {
    let dir = std::env::home_dir().ok_or_else(|| io::Error::other("no home directory"))?.join(".local/share/tama");
    fs::create_dir_all(&dir)?;
    let path = dir.join("hub-token");
    match OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path) {
        Ok(mut file) => {
            let token = random_hex(32);
            file.write_all(token.as_bytes())?;
            Ok(token)
        }
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            let token = fs::read_to_string(&path)?.trim().to_string();
            // An empty token would accept an empty "Bearer ".
            if token.is_empty() {
                return Err(io::Error::other(format!("{} is empty; delete it and try again", path.display())));
            }
            Ok(token)
        }
        Err(e) => Err(e),
    }
}

async fn tailscale_ip() -> io::Result<Ipv4Addr> {
    let output = Command::new("tailscale").args(["ip", "-4"]).output().await?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    stdout.trim().parse().map_err(|_| io::Error::other("tailscale has no address"))
}

/// The QR code carries the token: whoever scans it can approve commands and type here.
async fn pair(port: u16) -> io::Result<()> {
    let address = format!("http://{}:{port}/", tailscale_ip().await?);
    let link = format!("{address}#{}", load_or_create_token()?);
    let code = QrCode::new(link).map_err(|e| io::Error::other(e.to_string()))?;
    // Forced black on white: cameras struggle with the inverse a dark terminal would show.
    for line in code.render::<unicode::Dense1x2>().build().lines() {
        println!("\x1b[30;107m{line}\x1b[0m");
    }
    println!("scan it with the phone (Tailscale on) to open {address}");
    Ok(())
}

async fn bind_phone(port: u16) -> io::Result<TcpListener> {
    TcpListener::bind(SocketAddr::from((tailscale_ip().await?, port))).await
}

/// Tailscale may come up long after the hub does.
async fn serve_phone(hub: Arc<Hub>, port: u16) {
    let mut is_reported = false;
    let listener = loop {
        match bind_phone(port).await {
            Ok(listener) => break listener,
            Err(e) if !is_reported => {
                eprintln!("phone: waiting for Tailscale ({e})");
                is_reported = true;
            }
            Err(_) => {}
        }
        tokio::time::sleep(TAILSCALE_RETRY).await;
    };
    if let Ok(address) = listener.local_addr() {
        println!("phone: http://{address}");
    }
    if let Err(e) = axum::serve(listener, http::api_routes(hub)).await {
        eprintln!("phone: server stopped ({e})");
    }
}

async fn run(port: u16) -> io::Result<()> {
    let hub = Hub::new(load_or_create_token()?);
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
    println!("hooks: http://127.0.0.1:{port}/hook");
    tokio::spawn(serve_phone(hub.clone(), port));
    tokio::spawn(http::drop_dead_sessions(hub.clone()));
    screen::restore_all();
    review_api::drop_old_uploads();
    axum::serve(listener, http::local_routes(hub)).await
}

#[tokio::main]
async fn main() -> io::Result<()> {
    let port = match std::env::var("TAMA_HUB_PORT") {
        Ok(port) => port.parse().map_err(|_| io::Error::other("TAMA_HUB_PORT is not a port"))?,
        Err(_) => DEFAULT_PORT,
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => run(port).await,
        ["setup"] => setup::install(port),
        ["uninstall"] => setup::uninstall(port),
        ["service", "install"] => service::install(port),
        ["service", "uninstall"] => service::uninstall(),
        ["pair"] => pair(port).await,
        ["token"] => load_or_create_token().map(|token| println!("{token}")),
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    }
}
