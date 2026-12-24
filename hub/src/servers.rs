//! Finds the web servers the user is running on this computer.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;
use std::time::Duration;

use serde::Serialize;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::process::Command;
use tokio::task::JoinSet;

const PROBE_TIMEOUT: Duration = Duration::from_millis(1_500);
const PROBE_BYTES: u64 = 64 * 1024;
const TITLE_CHARS: usize = 100;
const LISTENING: &str = "0A";

#[derive(Debug, Serialize)]
pub struct Server {
    pub port: u16,
    pub pid: u32,
    process: String,
    cwd: PathBuf,
    title: Option<String>,
}

/// The user's processes that listen where this computer can reach them, by port.
// shortcut: reads /proc, so Linux only; replace it when the hub gets a macOS build.
fn listeners() -> HashMap<u16, u32> {
    let Ok(myself) = fs::metadata("/proc/self") else { return HashMap::new() };
    let tables = ["/proc/net/tcp", "/proc/net/tcp6"].map(|path| fs::read_to_string(path).unwrap_or_default());
    let sockets: HashMap<String, u16> = tables.iter().flat_map(|table| listening(table, myself.uid())).collect();
    let mut found = HashMap::new();
    for process in fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Some(pid) = process.file_name().to_str().and_then(|name| name.parse::<u32>().ok()) else { continue };
        for file in fs::read_dir(process.path().join("fd")).into_iter().flatten().flatten() {
            let Ok(target) = fs::read_link(file.path()) else { continue };
            let inode = target.to_str().and_then(|target| target.strip_prefix("socket:[")?.strip_suffix(']'));
            if let Some(port) = inode.and_then(|inode| sockets.get(inode)) {
                // The first one to open it: its children may share it.
                found.entry(*port).and_modify(|known: &mut u32| *known = pid.min(*known)).or_insert(pid);
            }
        }
    }
    found
}

/// Inode and port of each socket of `user` that listens on loopback or everywhere.
fn listening(table: &str, user: u32) -> Vec<(String, u16)> {
    let read = |line: &str| {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let (address, port) = fields.get(1)?.split_once(':')?;
        let is_ours = *fields.get(3)? == LISTENING && fields.get(7)?.parse() == Ok(user);
        // "::1", and 127.0.0.1 also as IPv6; each group of four bytes is reversed.
        let is_near = address.bytes().all(|byte| byte == b'0') || address.ends_with("7F") || address == "00000000000000000000000001000000";
        (is_ours && is_near).then_some((fields.get(9)?.to_string(), u16::from_str_radix(port, 16).ok()?))
    };
    table.lines().filter_map(read).collect()
}

pub async fn connect(port: u16) -> io::Result<TcpStream> {
    match TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await {
        Ok(stream) => Ok(stream),
        // Some listen only there.
        Err(_) => TcpStream::connect((IpAddr::V6(Ipv6Addr::LOCALHOST), port)).await,
    }
}

/// The ones that speak HTTP, by port. `is_wanted` tells which ports may be asked.
pub async fn list(is_wanted: impl Fn(u16) -> bool) -> Vec<Server> {
    let found = tokio::task::spawn_blocking(listeners).await.unwrap_or_default();
    let mut asking = JoinSet::new();
    for (port, pid) in found.into_iter().filter(|(port, _)| is_wanted(*port)) {
        asking.spawn(async move {
            let title = tokio::time::timeout(PROBE_TIMEOUT, probe(port)).await.ok()??;
            let process = PathBuf::from(format!("/proc/{pid}"));
            Some(Server {
                port,
                pid,
                process: fs::read_to_string(process.join("comm")).unwrap_or_default().trim().into(),
                cwd: fs::read_link(process.join("cwd")).unwrap_or_default(),
                title,
            })
        });
    }
    // Claude listens for its editor plugins: nothing to see, and stopping it would end a session.
    let is_shown = |server: &Server| server.process != "claude";
    let mut servers: Vec<Server> = asking.join_all().await.into_iter().flatten().filter(is_shown).collect();
    servers.sort_by_key(|server| server.port);
    servers
}

/// `None` when it is not HTTP.
async fn probe(port: u16) -> Option<Option<String>> {
    let mut stream = connect(port).await.ok()?;
    let request = format!("GET / HTTP/1.0\r\nHost: localhost:{port}\r\nAccept: text/html\r\nAccept-Encoding: identity\r\n\r\n");
    stream.write_all(request.as_bytes()).await.ok()?;
    let mut start = Vec::new();
    stream.take(PROBE_BYTES).read_to_end(&mut start).await.ok()?;
    let answer = String::from_utf8_lossy(&start);
    answer.starts_with("HTTP/").then(|| title(&answer))
}

fn title(page: &str) -> Option<String> {
    let lower = page.to_ascii_lowercase();
    let tag = lower.find("<title")?;
    let start = tag + lower[tag..].find('>')? + 1;
    let end = start + lower[start..].find("</title")?;
    let title: String = page[start..end].split_whitespace().collect::<Vec<_>>().join(" ").chars().take(TITLE_CHARS).collect();
    Some(title).filter(|title| !title.is_empty())
}

/// Asks the process to end, if it still is the one that listens there.
pub async fn stop(port: u16, pid: u32) -> io::Result<()> {
    let found = tokio::task::spawn_blocking(listeners).await.unwrap_or_default();
    if found.get(&port) != Some(&pid) || pid == std::process::id() {
        return Err(io::Error::other("no_server"));
    }
    let status = Command::new("kill").args(["-TERM", &pid.to_string()]).status().await?;
    if status.success() { Ok(()) } else { Err(io::Error::other("no_server")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_who_listens() {
        let row = |address: &str, state: &str, user: u32| format!("0: {address} 0:0 {state} 0:0 0:0 0 {user} 0 77 1");
        let port = |line: String| listening(&line, 1000);
        assert_eq!(port(row("0100007F:1435", "0A", 1000)), [("77".to_string(), 5173)]);
        assert_eq!(port(row("00000000000000000000000001000000:1435", "0A", 1000)).len(), 1);
        assert_eq!(port(row("00000000000000000000000000000000:1435", "0A", 1000)).len(), 1);
        for other in [row("0100007F:1435", "01", 1000), row("0100007F:1435", "0A", 0), row("0101A8C0:1435", "0A", 1000)] {
            assert!(port(other).is_empty());
        }
    }

    #[tokio::test]
    async fn finds_a_server_and_its_title() {
        assert_eq!(title("<html><TITLE lang=x>\n My  app </title>").as_deref(), Some("My app"));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            assert!(stream.read(&mut [0; 1024]).await.unwrap() > 0);
            stream.write_all(b"HTTP/1.0 200 OK\r\n\r\n<title>hi</title>").await.unwrap();
        });
        let servers = list(|each| each == port).await;
        assert_eq!((servers.len(), servers[0].pid, servers[0].title.as_deref()), (1, std::process::id(), Some("hi")));
        assert!(stop(port, std::process::id()).await.is_err(), "never itself");
    }
}
