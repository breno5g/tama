mod agents;
mod args;
mod cli;
mod decision;
mod devices;
mod devices_api;
mod doctor;
mod event;
mod files;
mod folders;
mod folders_api;
mod git;
mod health;
mod http;
mod live;
mod options;
mod options_api;
mod page;
mod pane;
mod panes_api;
mod peer;
mod presence;
mod preview;
mod preview_api;
mod project;
mod refusal;
mod review_api;
mod rewind;
mod saved;
mod screen;
mod scripts;
mod scripts_api;
mod servers;
mod service;
mod session_api;
mod setup;
mod shells;
mod shortcuts;
mod state;
mod statusline;
mod tmux;
mod transcript;
mod usage;
mod usage_api;
mod views;

use std::fs;
use std::io::{self, Read};
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use qrcode::QrCode;
use qrcode::render::unicode;
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::process::Command;

use cli::data_dir;
use devices::Devices;
use http::Hub;
use options::Options;
use preview::Previews;

const DEFAULT_PORT: u16 = 8263; // the TUI's HTTP server owns 8262
const TAILSCALE_RETRY: Duration = Duration::from_secs(10);
const USAGE: &str = "usage: tama-hub                     run the hub
       tama-hub <folder>            open the tmux session of a project, or go back to it
       tama-hub restore             open tmux again as it was before it ended
       tama-hub setup [<folder>]    add its hooks to Claude Code, or only to a project
       tama-hub uninstall [<folder>]
                                    remove them
       tama-hub skill               teach Claude Code to use the commands for scripts
       tama-hub options             show the options
       tama-hub set <option> <value>
       tama-hub service install     run it in the background, at every login
       tama-hub service uninstall   stop doing that
       tama-hub pair                show the QR code that opens it on the phone
       tama-hub devices             list the paired devices
       tama-hub revoke <id>|all     cut one off, or all of them
       tama-hub preview [<ports>]   which local servers phones may open: all, none, or 3000-3999,5173
       tama-hub limits on|off       learn the plan limits from the status line of Claude Code
       tama-hub doctor              check what works, and how to fix the rest

for scripts, on every paired device:
       tama-hub notify <text> [--title <title>] [--from <name>] [--link <url>] [--image <file or url>]
                       [--error] [--silent]
       tama-hub show <file, port or local address> [text]
                                    put it in the conversation, to open with a tap
       tama-hub ask <question> [--options a,b] [--from <name>] [--timeout 10m]
                                    wait for the answer and print it; fail without one
       tama-hub job start <id> [title]
       tama-hub job update <id> [step] [--percent 40]
       tama-hub job end <id> [result] [--error]
       tama-hub token               print the API token, for scripts";

pub fn random_hex(bytes: usize) -> String {
    let mut random = vec![0; bytes];
    fs::File::open("/dev/urandom")
        .and_then(|mut source| source.read_exact(&mut random))
        .expect("/dev/urandom is readable");
    random.iter().map(|byte| format!("{byte:02x}")).collect()
}

async fn tailscale_ip() -> io::Result<Ipv4Addr> {
    let output = Command::new("tailscale").args(["ip", "-4"]).output().await?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    stdout.trim().parse().map_err(|_| io::Error::other("tailscale has no address"))
}

/// Whoever scans the QR code first can approve commands and type here.
async fn pair(port: u16) -> io::Result<()> {
    let answer: Value = serde_json::from_str(&cli::Hub { port }.post("/api/pairings", &json!({})).await?)?;
    let link = answer["link"].as_str().ok_or_else(|| io::Error::other("no address for the phone; is Tailscale up? See tama-hub doctor"))?;
    let code = QrCode::new(link).map_err(|e| io::Error::other(e.to_string()))?;
    // Forced black on white: cameras struggle with the inverse a dark terminal would show.
    for line in code.render::<unicode::Dense1x2>().build().lines() {
        println!("\x1b[30;107m{line}\x1b[0m");
    }
    println!("scan it with the tama app, or with the camera to use the browser (Tailscale on)\nor copy this link and tap \"Colar link\" in the app:\n{link}\nit works once, for 10 minutes");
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
    let devices = Devices::load(data_dir()?)?;
    let previews = Previews::new(devices.clone(), data_dir()?.join("hub-preview-ports"), port)?;
    let hub = Hub::new(devices, previews, data_dir()?.join("hub-quiet"));
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
    println!("hooks: http://127.0.0.1:{port}/hook");
    tokio::spawn(serve_phone(hub.clone(), port));
    tokio::spawn(http::drop_dead_sessions(hub.clone()));
    tokio::spawn(options_api::fetch_often(hub.clone()));
    tokio::spawn(saved::save_often(hub.clone()));
    screen::restore_all();
    review_api::drop_old_uploads();
    axum::serve(listener, http::local_routes(hub).into_make_service_with_connect_info::<SocketAddr>()).await
}

#[tokio::main]
async fn main() {
    if let Err(e) = run_command().await {
        eprintln!("tama-hub: {e}");
        std::process::exit(1);
    }
}

async fn run_command() -> io::Result<()> {
    let port = match std::env::var("TAMA_HUB_PORT") {
        Ok(port) => port.parse().map_err(|_| io::Error::other("TAMA_HUB_PORT is not a port"))?,
        Err(_) => DEFAULT_PORT,
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => run(port).await,
        ["setup"] => setup::install(port, None),
        ["setup", project] => setup::install(port, Some(project.as_ref())),
        ["uninstall"] => setup::uninstall(port, None),
        ["uninstall", project] => setup::uninstall(port, Some(project.as_ref())),
        ["skill"] => setup::install_skill(),
        ["restore"] => cli::Hub { port }.post("/api/saved-tmux/restore", &json!({})).await.map(drop),
        ["options"] => cli::show_options(&Options::load()),
        ["set", name, value] => cli::show_options(&Options::set(name, value)?),
        ["service", "install"] => service::install(port),
        ["service", "uninstall"] => service::uninstall(),
        ["pair"] => pair(port).await,
        ["devices"] => cli::show_devices(cli::Hub { port }).await,
        ["revoke", id] => cli::revoke(cli::Hub { port }, id).await,
        ["notify", ..] => cli::notify(cli::Hub { port }, &args[1..]).await,
        ["show", wanted, ..] => cli::show(cli::Hub { port }, wanted, &args[2..]).await,
        ["ask", ..] => cli::ask(cli::Hub { port }, &args[1..]).await,
        ["job", step @ ("start" | "update" | "end"), id, ..] => cli::job(cli::Hub { port }, step, id, &args[3..]).await,
        ["preview"] => cli::preview_ports(cli::Hub { port }, None).await,
        ["preview", ports] => cli::preview_ports(cli::Hub { port }, Some(ports)).await,
        ["limits", state @ ("on" | "off")] => setup::follow_limits(port, state == "on"),
        ["statusline", ref original @ ..] => std::process::exit(statusline::run(port, original.first().copied()).await?),
        ["doctor"] => doctor::run(cli::Hub { port }).await,
        ["token"] => devices::load_or_create_shared(&data_dir()?).map(|token| println!("{token}")),
        [folder] if folder.contains(['/', '.', '~']) || std::path::Path::new(folder).is_dir() => project::open(folder),
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    }
}
