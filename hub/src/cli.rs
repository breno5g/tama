//! The commands that talk to the hub running on this computer.

use std::io;
use std::path::PathBuf;
use std::process::Stdio;

use serde::Serialize;
use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use tokio::signal::unix::{SignalKind, signal};

use crate::args::{Args, seconds};
use crate::devices;
use crate::devices_api;
use crate::options::Options;
use crate::preview_api::{Limit, PORTS};
use crate::scripts::{JobEnd, JobUpdate, NewAlert, Shown};
use crate::scripts_api::{ALERTS, ASKS, Caller, JOB_ENDS, JOBS, Question, SHOWS, Show};

const ANSWER_SECS: u64 = 5;
/// The hub may be copying an image.
const ALERT_SECS: u64 = 15;
/// curl's exit codes.
const COULD_NOT_CONNECT: i32 = 7;
const TIMED_OUT: i32 = 28;

pub fn data_dir() -> io::Result<PathBuf> {
    Ok(std::env::home_dir().ok_or_else(|| io::Error::other("no home directory"))?.join(".local/share/tama"))
}

/// The hub at this port of this computer.
#[derive(Clone, Copy)]
pub struct Hub {
    pub port: u16,
}

impl Hub {
    pub async fn get(self, path: &str) -> io::Result<String> {
        self.request("GET", path, None, Some(ANSWER_SECS)).await
    }

    pub async fn post(self, path: &str, body: &impl Serialize) -> io::Result<String> {
        self.request("POST", path, Some(serde_json::to_string(body)?), Some(ANSWER_SECS)).await
    }

    async fn request(self, method: &str, path: &str, body: Option<String>, wait_secs: Option<u64>) -> io::Result<String> {
        let token = devices::load_or_create_shared(&data_dir()?)?;
        // Not as arguments, which every user of this computer could read.
        let mut config = format!("header = \"Authorization: Bearer {token}\"\nheader = \"Content-Type: application/json\"\n");
        if let Some(body) = body {
            config += &format!("data = \"{}\"\n", body.replace('\\', "\\\\").replace('"', "\\\""));
        }
        if let Some(secs) = wait_secs {
            config += &format!("max-time = {secs}\n");
        }
        let url = format!("http://127.0.0.1:{}{path}", self.port);
        let mut curl = Command::new("curl")
            .args(["--silent", "--fail", "--request", method, "--config", "-", &url])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .kill_on_drop(true)
            .spawn()?;
        let mut stdin = curl.stdin.take().expect("stdin is piped");
        stdin.write_all(config.as_bytes()).await?;
        drop(stdin);
        let output = curl.wait_with_output().await?;
        match output.status.code() {
            Some(0) => Ok(String::from_utf8_lossy(&output.stdout).into_owned()),
            Some(COULD_NOT_CONNECT) => Err(io::Error::other(format!("no hub on port {}; try `tama-hub doctor`", self.port))),
            Some(TIMED_OUT) => Err(io::Error::new(io::ErrorKind::TimedOut, "no answer in time")),
            _ => Err(io::Error::other(format!("the hub refused {path}"))),
        }
    }
}

pub fn show_options(options: &Options) -> io::Result<()> {
    println!("{}", serde_json::to_string_pretty(options)?);
    Ok(())
}

/// Without `ports`, only says what they are.
pub async fn preview_ports(hub: Hub, ports: Option<&str>) -> io::Result<()> {
    if let Some(ports) = ports {
        hub.post(PORTS, &Limit { ports: ports.into() }).await?;
    }
    let limit: Limit = serde_json::from_str(&hub.get(PORTS).await?)?;
    println!("{}", limit.ports);
    Ok(())
}

/// The hub runs in another folder.
fn full_path(image: String) -> io::Result<String> {
    if image.contains("://") {
        return Ok(image);
    }
    let path = std::fs::canonicalize(&image).map_err(|e| io::Error::other(format!("{image}: {e}")))?;
    path.into_os_string().into_string().map_err(|_| io::Error::other("the path is not UTF-8"))
}

pub async fn notify(hub: Hub, args: &[String]) -> io::Result<()> {
    let args = Args::parse(args, &["--title", "--from", "--link", "--image"], &["--error", "--silent"]).map_err(io::Error::other)?;
    let alert = NewAlert {
        text: args.text("the message").map_err(io::Error::other)?,
        title: args.option("--title"),
        origin: args.option("--from"),
        is_error: args.has("--error"),
        is_silent: args.has("--silent"),
        url: args.option("--link"),
        image: args.option("--image").map(full_path).transpose()?,
        ..NewAlert::default()
    };
    hub.request("POST", ALERTS, Some(serde_json::to_string(&alert)?), Some(ALERT_SECS)).await.map(drop)
}

/// "5173" and "http://127.0.0.1:5173/a" as "http://localhost:5173/a"; nothing for a file.
fn local_address(wanted: &str) -> Option<String> {
    if wanted.parse::<u16>().is_ok() {
        return Some(format!("http://localhost:{wanted}/"));
    }
    let rest = wanted.strip_prefix("http://").unwrap_or(wanted);
    ["localhost:", "127.0.0.1:"].iter().find_map(|host| rest.strip_prefix(host)).map(|rest| format!("http://localhost:{rest}"))
}

fn caller() -> Caller {
    let from = |name: &str| std::env::var(name).unwrap_or_default();
    Caller { tmux: from("TMUX"), pane: from("TMUX_PANE") }
}

/// Puts a file or a page of this computer in the conversation, on every device.
pub async fn show(hub: Hub, wanted: &str, args: &[String]) -> io::Result<()> {
    let address = local_address(wanted);
    let is_server = address.is_some();
    let show = match address {
        Some(address) => address,
        None if wanted.contains("://") => return Err(io::Error::other("only pages of this computer; for others, use `notify --link`")),
        None => full_path(wanted.into())?,
    };
    let name = show.strip_prefix("http://").unwrap_or_else(|| show.rsplit('/').next().unwrap_or_default());
    let text = Args::parse(args, &[], &[]).map_err(io::Error::other)?.text("").unwrap_or_else(|_| name.into());
    let body = Show { show, text, caller: caller() };
    hub.post(SHOWS, &body).await.map(drop).map_err(|e| match is_server {
        true => io::Error::other(format!("{e}: does a server answer at {}, and does `tama-hub preview` allow its port?", body.show)),
        false => e,
    })?;
    println!("{}", Shown { show: body.show, text: body.text }.line());
    Ok(())
}

/// Prints the answer. Fails when none comes, so that a script can tell.
pub async fn ask(hub: Hub, args: &[String]) -> io::Result<()> {
    let args = Args::parse(args, &["--options", "--from", "--timeout"], &[]).map_err(io::Error::other)?;
    let question = Question {
        text: args.text("the question").map_err(io::Error::other)?,
        options: args.choices("--options"),
        origin: args.option("--from"),
        caller: caller(),
    };
    let wait = args.option("--timeout").map(|timeout| seconds(&timeout)).transpose().map_err(io::Error::other)?;
    let mut killed = signal(SignalKind::terminate())?;
    let reply = tokio::select! {
        reply = hub.request("POST", ASKS, Some(serde_json::to_string(&question)?), wait) => reply?,
        // Ending curl too takes the question off the phone.
        _ = killed.recv() => return Err(io::Error::other("stopped before the answer")),
    };
    let reply: Value = serde_json::from_str(&reply)?;
    println!("{}", reply["answer"].as_str().ok_or_else(|| io::Error::other("declined"))?);
    Ok(())
}

pub async fn job(hub: Hub, step: &str, id: &str, args: &[String]) -> io::Result<()> {
    let args = Args::parse(args, &["--percent"], &["--error"]).map_err(io::Error::other)?;
    let text = args.text("").ok();
    if step == "end" {
        return hub.post(JOB_ENDS, &JobEnd { id: id.into(), text, is_error: args.has("--error") }).await.map(drop);
    }
    let is_percent = |percent: String| percent.parse().ok().filter(|percent| *percent <= 100).ok_or("--percent goes from 0 to 100");
    let percent = args.option("--percent").map(is_percent).transpose().map_err(io::Error::other)?;
    let is_start = step == "start";
    // What follows the name is the title at the start, and the current step later.
    let (title, text) = if is_start { (text, None) } else { (None, text) };
    hub.post(JOBS, &JobUpdate { id: id.into(), is_start, title, text, percent }).await.map(drop)
}

pub async fn list_devices(hub: Hub) -> io::Result<Vec<Value>> {
    Ok(serde_json::from_str(&hub.get(devices_api::DEVICES).await?)?)
}

pub async fn show_devices(hub: Hub) -> io::Result<()> {
    for device in list_devices(hub).await? {
        let id = device["id"].as_str().unwrap_or_default();
        let name = if id == devices::SHARED { "token of `tama-hub token`" } else { device["name"].as_str().unwrap_or_default() };
        let state = if device["is_connected"] == true { "  connected" } else { "" };
        println!("{id:<10}{name}{state}");
    }
    Ok(())
}

pub async fn revoke(hub: Hub, id: &str) -> io::Result<()> {
    let ids: Vec<String> = if id == "all" {
        // The shared token goes last: this command uses it.
        list_devices(hub).await?.iter().filter_map(|device| device["id"].as_str().map(str::to_string)).collect()
    } else {
        vec![id.into()]
    };
    for id in ids {
        hub.post(&format!("{}/{id}/revoke", devices_api::DEVICES), &json!({})).await?;
        println!("revoked {id}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_an_address_of_this_computer_from_a_file() {
        assert_eq!(local_address("5173").as_deref(), Some("http://localhost:5173/"));
        assert_eq!(local_address("http://127.0.0.1:80/a?b").as_deref(), Some("http://localhost:80/a?b"));
        assert_eq!(local_address("localhost:3000/a").as_deref(), Some("http://localhost:3000/a"));
        for file in ["a.png", "./5173", "http://example.com/a", "http://localhost.example:80/"] {
            assert_eq!(local_address(file), None, "{file}");
        }
    }
}
