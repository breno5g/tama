mod agents;
mod decision;
mod devices;
mod devices_api;
mod event;
mod files;
mod git;
mod http;
mod live;
mod page;
mod pane;
mod panes_api;
mod peer;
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

use std::fs;
use std::io::{self, Read};
use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use qrcode::QrCode;
use qrcode::render::unicode;
use serde_json::Value;
use tokio::io::AsyncWriteExt;
use tokio::net::TcpListener;
use tokio::process::Command;

use devices::Devices;
use http::Hub;

const DEFAULT_PORT: u16 = 8263; // the TUI's HTTP server owns 8262
const TAILSCALE_RETRY: Duration = Duration::from_secs(10);
const USAGE: &str = "usage: tama-hub                     run the hub
       tama-hub setup               add its hooks to Claude Code
       tama-hub uninstall           remove its hooks from Claude Code
       tama-hub service install     run it in the background, at every login
       tama-hub service uninstall   stop doing that
       tama-hub pair                show the QR code that opens it on the phone
       tama-hub devices             list the paired devices
       tama-hub revoke <id>|all     cut one off, or all of them
       tama-hub token               print the API token, for scripts";

pub fn random_hex(bytes: usize) -> String {
    let mut random = vec![0; bytes];
    fs::File::open("/dev/urandom")
        .and_then(|mut source| source.read_exact(&mut random))
        .expect("/dev/urandom is readable");
    random.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn data_dir() -> io::Result<PathBuf> {
    Ok(std::env::home_dir().ok_or_else(|| io::Error::other("no home directory"))?.join(".local/share/tama"))
}

/// Asks the hub that is running on this computer.
async fn ask_hub(port: u16, method: &str, path: &str) -> io::Result<String> {
    let token = devices::load_or_create_shared(&data_dir()?)?;
    let url = format!("http://127.0.0.1:{port}{path}");
    let mut curl = Command::new("curl")
        .args(["--silent", "--show-error", "--fail", "--max-time", "5", "--request", method, "--config", "-", &url])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    // Not as an argument, which every user of this computer could read.
    let mut config = curl.stdin.take().expect("stdin is piped");
    config.write_all(format!("header = \"Authorization: Bearer {token}\"\n").as_bytes()).await?;
    drop(config);
    let output = curl.wait_with_output().await?;
    if !output.status.success() {
        return Err(io::Error::other(format!("the hub did not accept it; is it running on port {port}?")));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

async fn list_devices(port: u16) -> io::Result<Vec<Value>> {
    Ok(serde_json::from_str(&ask_hub(port, "GET", devices_api::DEVICES).await?)?)
}

async fn show_devices(port: u16) -> io::Result<()> {
    for device in list_devices(port).await? {
        let id = device["id"].as_str().unwrap_or_default();
        let name = if id == devices::SHARED { "token of `tama-hub token`" } else { device["name"].as_str().unwrap_or_default() };
        let state = if device["is_connected"] == true { "  connected" } else { "" };
        println!("{id:<10}{name}{state}");
    }
    Ok(())
}

async fn revoke(port: u16, id: &str) -> io::Result<()> {
    let ids: Vec<String> = if id == "all" {
        // The shared token goes last: this command uses it.
        list_devices(port).await?.iter().filter_map(|device| device["id"].as_str().map(str::to_string)).collect()
    } else {
        vec![id.into()]
    };
    for id in ids {
        ask_hub(port, "POST", &format!("{}/{id}/revoke", devices_api::DEVICES)).await?;
        println!("revoked {id}");
    }
    Ok(())
}

async fn tailscale_ip() -> io::Result<Ipv4Addr> {
    let output = Command::new("tailscale").args(["ip", "-4"]).output().await?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    stdout.trim().parse().map_err(|_| io::Error::other("tailscale has no address"))
}

/// Whoever scans the QR code first can approve commands and type here.
async fn pair(port: u16) -> io::Result<()> {
    let address = format!("http://{}:{port}/", tailscale_ip().await?);
    let answer: Value = serde_json::from_str(&ask_hub(port, "POST", "/api/pairings").await?)?;
    let link = format!("{address}#{}", answer["code"].as_str().ok_or_else(|| io::Error::other("the hub gave no code"))?);
    let code = QrCode::new(link).map_err(|e| io::Error::other(e.to_string()))?;
    // Forced black on white: cameras struggle with the inverse a dark terminal would show.
    for line in code.render::<unicode::Dense1x2>().build().lines() {
        println!("\x1b[30;107m{line}\x1b[0m");
    }
    println!("scan it with the phone (Tailscale on) to open {address}\nit works once, for 10 minutes");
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
    let hub = Hub::new(Devices::load(data_dir()?)?);
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
    println!("hooks: http://127.0.0.1:{port}/hook");
    tokio::spawn(serve_phone(hub.clone(), port));
    tokio::spawn(http::drop_dead_sessions(hub.clone()));
    screen::restore_all();
    review_api::drop_old_uploads();
    axum::serve(listener, http::local_routes(hub).into_make_service_with_connect_info::<SocketAddr>()).await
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
        ["devices"] => show_devices(port).await,
        ["revoke", id] => revoke(port, id).await,
        ["token"] => devices::load_or_create_shared(&data_dir()?).map(|token| println!("{token}")),
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    }
}
