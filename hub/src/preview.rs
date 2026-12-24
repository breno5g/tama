//! Shows on the phone a web server that only this computer reaches.
//!
//! Each server gets a port of its own on the Tailscale address, so that its
//! absolute paths and WebSockets work. Whoever opens it must bring the cookie
//! that a link made by the hub leaves there.

use std::collections::HashMap;
use std::io;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, copy};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;

use crate::devices::{Caller, Devices};
use crate::random_hex;
use crate::servers;

/// Away from the server's own port, which it needs free to start again.
const PORT_DISTANCE: u16 = 20_000;
const KEY_TTL: Duration = Duration::from_secs(120);
const HEAD_BYTES: usize = 64 * 1024;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// The first page of a development server may take long to build.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(5 * 60);
const COOKIE: &str = "tama_preview";
const OPEN: &str = "/__tama/open?key=";
const PICKER: &str = "/__tama/picker.js";
const PICKER_TAG: &[u8] = b"<script src=\"/__tama/picker.js\"></script>";

/// Which ports may be shown: "all", "none", or a list such as "3000-3999,5173".
#[derive(Debug, Clone, PartialEq)]
pub enum Ports {
    All,
    Only(Vec<(u16, u16)>),
}

impl Ports {
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim() {
            "all" => return Some(Ports::All),
            "none" => return Some(Ports::Only(Vec::new())),
            _ => {}
        }
        let range = |part: &str| {
            let (first, last) = part.split_once('-').unwrap_or((part, part));
            let (first, last) = (first.trim().parse().ok()?, last.trim().parse().ok()?);
            (first <= last).then_some((first, last))
        };
        text.split(',').map(range).collect::<Option<_>>().map(Ports::Only)
    }

    pub fn allows(&self, port: u16) -> bool {
        match self {
            Ports::All => true,
            Ports::Only(ranges) => ranges.iter().any(|(first, last)| (*first..=*last).contains(&port)),
        }
    }
}

impl std::fmt::Display for Ports {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Ports::Only(ranges) = self else { return out.write_str("all") };
        let part = |(first, last): &(u16, u16)| if first == last { first.to_string() } else { format!("{first}-{last}") };
        let parts: Vec<String> = ranges.iter().map(part).collect();
        out.write_str(if parts.is_empty() { "none" } else { "" })?;
        out.write_str(&parts.join(","))
    }
}

pub struct Previews {
    devices: Arc<Devices>,
    ports_path: PathBuf,
    ports: RwLock<Ports>,
    /// The hub's own port, which is never shown: through here `/hook` would take anyone for this user.
    pub hub_port: u16,
    /// Where each server is shown.
    shown: tokio::sync::Mutex<HashMap<u16, SocketAddr>>,
    /// Good for one opening, of one page.
    keys: Mutex<HashMap<String, Key>>,
    cookies: Mutex<HashMap<String, Caller>>,
}

struct Key {
    caller: Caller,
    path: String,
    at: Instant,
}

/// It goes in a header, after the address of the server.
fn is_path(path: &str) -> bool {
    path.starts_with('/') && path.bytes().all(|byte| byte.is_ascii_graphic())
}

impl Previews {
    pub fn new(devices: Arc<Devices>, ports_path: PathBuf, hub_port: u16) -> io::Result<Arc<Self>> {
        let ports = match std::fs::read_to_string(&ports_path) {
            // A limit that cannot be read must not turn into no limit.
            Ok(text) => Ports::parse(&text).ok_or_else(|| io::Error::other(format!("{} is not a list of ports", ports_path.display())))?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ports::All,
            Err(e) => return Err(e),
        };
        Ok(Arc::new(Previews {
            devices,
            ports_path,
            ports: RwLock::new(ports),
            hub_port,
            shown: Default::default(),
            keys: Default::default(),
            cookies: Default::default(),
        }))
    }

    pub fn ports(&self) -> Ports {
        self.ports.read().expect("no panics while held").clone()
    }

    pub fn limit(&self, ports: Ports) -> io::Result<()> {
        std::fs::write(&self.ports_path, ports.to_string())?;
        *self.ports.write().expect("no panics while held") = ports;
        Ok(())
    }

    pub fn allows(&self, port: u16) -> bool {
        port != self.hub_port && self.ports().allows(port)
    }

    /// A link that opens a page of the server at `port` for `caller`.
    pub async fn open(self: &Arc<Self>, port: u16, path: String, caller: Caller) -> io::Result<String> {
        if !is_path(&path) {
            return Err(io::Error::other("bad_link"));
        }
        if !self.allows(port) {
            return Err(io::Error::other("port_not_allowed"));
        }
        servers::connect(port).await.map_err(|_| io::Error::other("no_server"))?;
        let mut shown = self.shown.lock().await;
        let address = match shown.get(&port) {
            Some(address) => *address,
            None => {
                let listener = bind(port).await?;
                let address = listener.local_addr()?;
                tokio::spawn(self.clone().serve(listener, port));
                shown.insert(port, address);
                address
            }
        };
        let key = random_hex(32);
        let mut keys = self.keys.lock().expect("no panics while held");
        keys.retain(|_, key| key.at.elapsed() < KEY_TTL);
        keys.insert(key.clone(), Key { caller, path, at: Instant::now() });
        Ok(format!("http://{address}{OPEN}{key}"))
    }

    async fn serve(self: Arc<Self>, listener: TcpListener, port: u16) {
        let Ok(address) = listener.local_addr() else { return };
        loop {
            let phone = match listener.accept().await {
                Ok((phone, _)) => phone,
                Err(e) => {
                    eprintln!("preview of {port}: {e}");
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    continue;
                }
            };
            let previews = self.clone();
            tokio::spawn(async move {
                // It ends whenever either side leaves, which is not news.
                let _ = previews.handle(phone, port, address).await;
            });
        }
    }

    async fn handle(&self, mut phone: TcpStream, port: u16, address: SocketAddr) -> io::Result<()> {
        let (head, rest) = timeout(REQUEST_TIMEOUT, read_head(&mut phone, Vec::new())).await??;
        let request = Head::parse(&head).ok_or_else(|| io::Error::other("not HTTP"))?;
        let path = request.start.split(' ').nth(1).unwrap_or_default();
        if let Some(key) = path.strip_prefix(OPEN) {
            let key = self.keys.lock().expect("no panics while held").remove(key).filter(|key| key.at.elapsed() < KEY_TTL);
            let Some(Key { caller, path, .. }) = key else { return refuse(&mut phone, "403 Forbidden", "Este link venceu. Abra de novo pelo tama.").await };
            let secret = random_hex(32);
            self.cookies.lock().expect("no panics while held").insert(secret.clone(), caller);
            let answer = format!(
                "HTTP/1.1 302 Found\r\nLocation: http://{address}{path}\r\nSet-Cookie: {COOKIE}={secret}; Path=/; HttpOnly; SameSite=Lax\r\n{CLOSED}Content-Length: 0\r\n\r\n"
            );
            return phone.write_all(answer.as_bytes()).await;
        }
        let secret = request.cookie(COOKIE);
        let caller = secret.and_then(|secret| self.cookies.lock().expect("no panics while held").get(secret).cloned());
        let Some(caller) = caller.filter(|_| self.allows(port)) else {
            return refuse(&mut phone, "403 Forbidden", "Sem acesso. Abra pelo tama.").await;
        };
        tokio::select! {
            // First, so nothing passes from a device already cut off. Also ends an open WebSocket.
            biased;
            () = self.devices.revoked(caller) => Ok(()),
            done = forward(phone, &request, rest, port, address) => done,
        }
    }
}

const CLOSED: &str = "Connection: close\r\nCache-Control: no-store\r\n";

/// The same one each time, because what a page stores belongs to its port.
fn usual_port(port: u16) -> u16 {
    port.checked_add(PORT_DISTANCE).unwrap_or_else(|| port - PORT_DISTANCE)
}

async fn bind(port: u16) -> io::Result<TcpListener> {
    let ip = crate::tailscale_ip().await?;
    match TcpListener::bind((ip, usual_port(port))).await {
        Ok(listener) => Ok(listener),
        Err(_) => TcpListener::bind((ip, 0)).await,
    }
}

async fn refuse(phone: &mut TcpStream, status: &str, text: &str) -> io::Result<()> {
    let size = text.len();
    let answer = format!("HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\n{CLOSED}Content-Length: {size}\r\n\r\n{text}");
    phone.write_all(answer.as_bytes()).await
}

/// One request per connection, so that only its start has to be understood.
// shortcut: a page of hundreds of files opens a connection for each; keep them open if that feels slow.
async fn forward(mut phone: TcpStream, request: &Head<'_>, rest: Vec<u8>, port: u16, address: SocketAddr) -> io::Result<()> {
    if request.start.starts_with(&format!("GET {PICKER} ")) {
        let script = include_str!("../web/picker.js");
        let size = script.len();
        let answer = format!("HTTP/1.1 200 OK\r\nContent-Type: text/javascript; charset=utf-8\r\n{CLOSED}Content-Length: {size}\r\n\r\n{script}");
        return phone.write_all(answer.as_bytes()).await;
    }
    let Ok(mut server) = servers::connect(port).await else {
        return refuse(&mut phone, "502 Bad Gateway", &format!("Nada responde na porta {port} do PC.")).await;
    };
    let is_page = request.is_page();
    server.write_all(request.for_server(port, address, is_page).as_bytes()).await?;
    server.write_all(&rest).await?;

    let (mut from_phone, mut to_phone) = phone.split();
    let (mut from_server, mut to_server) = server.split();
    let sending = async {
        copy(&mut from_phone, &mut to_server).await?;
        to_server.shutdown().await
    };
    let answering = answer(&mut from_server, &mut to_phone, is_page, port, address);
    tokio::pin!(answering);
    // Both at once: a server may only answer after it has the whole upload.
    tokio::select! {
        done = &mut answering => return done,
        sent = sending => sent?,
    }
    answering.await
}

async fn answer(
    server: &mut (impl AsyncRead + Unpin),
    phone: &mut (impl AsyncWrite + Unpin),
    is_page: bool,
    port: u16,
    address: SocketAddr,
) -> io::Result<()> {
    let mut pending = Vec::new();
    let (head, rest) = loop {
        let (head, rest) = timeout(ANSWER_TIMEOUT, read_head(server, pending)).await??;
        // "Early hints" and the like come before the answer.
        if head.split(' ').nth(1).is_some_and(|status| status.starts_with('1') && status != "101") {
            pending = rest;
            continue;
        }
        break (head, rest);
    };
    let answer = Head::parse(&head).ok_or_else(|| io::Error::other("not HTTP"))?;
    let takes_picker = is_page && answer.takes_picker();
    phone.write_all(answer.for_phone(port, address, takes_picker).as_bytes()).await?;
    phone.write_all(&rest).await?;
    copy(server, phone).await?;
    if takes_picker {
        // After the end of the page, where browsers still run it.
        phone.write_all(PICKER_TAG).await?;
    }
    phone.shutdown().await
}

/// The first line and the headers, and what came after them. `start` was already read.
async fn read_head(source: &mut (impl AsyncRead + Unpin), start: Vec<u8>) -> io::Result<(String, Vec<u8>)> {
    let mut bytes = start;
    loop {
        if let Some(end) = bytes.windows(4).position(|window| window == b"\r\n\r\n") {
            let rest = bytes.split_off(end + 4);
            bytes.truncate(end);
            let head = String::from_utf8(bytes).map_err(|_| io::Error::other("not text"))?;
            return Ok((head, rest));
        }
        if bytes.len() > HEAD_BYTES {
            return Err(io::Error::other("too many headers"));
        }
        if source.read_buf(&mut bytes).await? == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
    }
}

struct Head<'a> {
    start: &'a str,
    headers: Vec<(&'a str, &'a str)>,
}

impl<'a> Head<'a> {
    fn parse(head: &'a str) -> Option<Self> {
        let mut lines = head.split("\r\n");
        let start = lines.next()?;
        let headers = lines.map(|line| line.split_once(':').map(|(name, value)| (name, value.trim()))).collect::<Option<_>>()?;
        Some(Head { start, headers })
    }

    fn get(&self, name: &str) -> Option<&'a str> {
        self.headers.iter().find(|(each, _)| each.eq_ignore_ascii_case(name)).map(|(_, value)| *value)
    }

    fn cookie(&self, name: &str) -> Option<&'a str> {
        self.get("cookie")?.split(';').find_map(|pair| pair.trim().split_once('=').filter(|(each, _)| *each == name)).map(|(_, value)| value)
    }

    /// Opening a page, instead of something in it.
    fn is_page(&self) -> bool {
        self.start.starts_with("GET ") && self.get("upgrade").is_none() && self.get("accept").is_some_and(|kinds| kinds.starts_with("text/html"))
    }

    /// As if the browser were on this computer.
    fn for_server(&self, port: u16, address: SocketAddr, is_page: bool) -> String {
        let (outside, inside) = (format!("http://{address}"), format!("http://localhost:{port}"));
        // An answer to HTTP/1.0 comes plain and ends with the connection, so the picker can be added to it.
        let mut head = if is_page { self.start.replace("HTTP/1.1", "HTTP/1.0") } else { self.start.into() };
        head += &format!("\r\nHost: localhost:{port}\r\n");
        let is_upgrade = self.get("upgrade").is_some();
        for (name, value) in &self.headers {
            let value = match name.to_ascii_lowercase().as_str() {
                "host" | "keep-alive" => continue,
                "connection" if !is_upgrade => continue,
                "accept-encoding" | "if-none-match" | "if-modified-since" if is_page => continue,
                "cookie" => {
                    let is_ours = |pair: &&str| pair.trim().split('=').next() == Some(COOKIE);
                    let others: Vec<&str> = value.split(';').filter(|pair| !is_ours(pair)).map(str::trim).collect();
                    if others.is_empty() {
                        continue;
                    }
                    others.join("; ")
                }
                // Only the preview's own: the server must still tell other sites apart.
                "origin" if *value == outside => inside.clone(),
                "referer" => value.strip_prefix(&outside).map_or(value.to_string(), |path| format!("{inside}{path}")),
                _ => value.to_string(),
            };
            head += &format!("{name}: {value}\r\n");
        }
        if !is_upgrade {
            head += "Connection: close\r\n";
        }
        head + "\r\n"
    }

    fn takes_picker(&self) -> bool {
        let is_html = self.get("content-type").is_some_and(|kind| kind.to_ascii_lowercase().starts_with("text/html"));
        let is_plain = self.get("content-encoding").is_none() && self.get("transfer-encoding").is_none();
        let has_body = !matches!(self.start.split(' ').nth(1), Some("204" | "304"));
        is_html && is_plain && has_body
    }

    /// The hub's page shows it in a frame, which these headers could forbid.
    fn for_phone(&self, port: u16, address: SocketAddr, takes_picker: bool) -> String {
        let mut head = format!("{}\r\n", self.start.replace("HTTP/1.0", "HTTP/1.1"));
        let is_upgrade = self.start.split(' ').nth(1) == Some("101");
        for (name, value) in &self.headers {
            let value = match name.to_ascii_lowercase().as_str() {
                "x-frame-options" | "content-security-policy" | "keep-alive" => continue,
                "connection" if !is_upgrade => continue,
                "content-length" if takes_picker => continue,
                "location" => {
                    let inside = ["localhost", "127.0.0.1"].map(|host| format!("http://{host}:{port}"));
                    let path = inside.iter().find_map(|inside| value.strip_prefix(inside)).filter(|path| path.is_empty() || path.starts_with('/'));
                    path.map_or(value.to_string(), |path| format!("http://{address}{path}"))
                }
                _ => value.to_string(),
            };
            head += &format!("{name}: {value}\r\n");
        }
        if !is_upgrade {
            head += "Connection: close\r\n";
        }
        head + "\r\n"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ADDRESS: &str = "100.64.0.1:25173";

    fn for_server(head: &str) -> String {
        let head = Head::parse(head).unwrap();
        head.for_server(5173, ADDRESS.parse().unwrap(), head.is_page())
    }

    #[test]
    fn limits_the_ports() {
        let some = Ports::parse("3000-3999, 5173").unwrap();
        assert!(some.allows(3000) && some.allows(3999) && some.allows(5173) && !some.allows(4000));
        assert_eq!(some.to_string(), "3000-3999,5173");
        assert!(Ports::parse("all").unwrap().allows(1) && !Ports::parse("none").unwrap().allows(1));
        for text in ["all", "none"] {
            assert_eq!(Ports::parse(text).unwrap().to_string(), text);
        }
        assert!(["", "x", "9-1", "70000", "1,"].into_iter().all(|text| Ports::parse(text).is_none()));
    }

    #[test]
    fn shows_every_port_somewhere() {
        assert_eq!([80, 5173, 45535, 45536, 65535].map(usual_port), [20080, 25173, 65535, 25536, 45535]);
    }

    #[test]
    fn looks_like_a_browser_on_this_computer() {
        let page = for_server(
            "GET /a HTTP/1.1\r\nHost: 100.64.0.1:25173\r\nAccept: text/html,*/*\r\nAccept-Encoding: gzip\r\nConnection: keep-alive\r\nReferer: http://100.64.0.1:25173/b\r\nCookie: a=1; tama_preview=secret; b=2",
        );
        assert!(page.starts_with("GET /a HTTP/1.0\r\nHost: localhost:5173\r\n"), "{page}");
        assert!(page.contains("Cookie: a=1; b=2\r\n") && page.contains("Referer: http://localhost:5173/b\r\n"));
        assert!(!page.contains("secret") && !page.contains("gzip") && !page.contains("keep-alive"));

        let socket = "GET / HTTP/1.1\r\nHost: x\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nOrigin: ";
        assert!(for_server(&format!("{socket}http://100.64.0.1:25173")).contains("Origin: http://localhost:5173\r\n"));
        let other = for_server(&format!("{socket}http://evil.example"));
        assert!(other.contains("Origin: http://evil.example\r\n") && other.contains("Connection: Upgrade\r\n"), "{other}");
    }

    #[test]
    fn answers_as_the_address_of_the_phone() {
        let head = |text: &str| Head::parse(text).unwrap().for_phone(5173, ADDRESS.parse().unwrap(), true);
        let page = head("HTTP/1.0 302 Found\r\nLocation: http://localhost:5173/login\r\nX-Frame-Options: DENY\r\nContent-Length: 5\r\nSet-Cookie: a=1");
        assert_eq!(page, "HTTP/1.1 302 Found\r\nLocation: http://100.64.0.1:25173/login\r\nSet-Cookie: a=1\r\nConnection: close\r\n\r\n");
        assert!(head("HTTP/1.1 302 Found\r\nLocation: http://localhost:51730/").contains("http://localhost:51730/"));
        assert!(head("HTTP/1.1 101 Switching\r\nConnection: Upgrade").contains("Connection: Upgrade"));
    }

    #[tokio::test]
    async fn sends_a_large_upload_before_the_answer() {
        const BYTES: usize = 5_000_000;
        let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = server.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut stream, _) = server.accept().await.unwrap();
            let (_, rest) = read_head(&mut stream, Vec::new()).await.unwrap();
            stream.read_exact(&mut vec![0; BYTES - rest.len()]).await.unwrap();
            stream.write_all(b"HTTP/1.1 200 OK\r\n\r\ngot it").await.unwrap();
        });
        let proxy = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut phone = TcpStream::connect(proxy.local_addr().unwrap()).await.unwrap();
        let (inside, _) = proxy.accept().await.unwrap();
        tokio::spawn(async move {
            let request = Head::parse("POST / HTTP/1.1").unwrap();
            forward(inside, &request, Vec::new(), port, ADDRESS.parse().unwrap()).await
        });
        phone.write_all(&vec![7; BYTES]).await.unwrap();
        let mut answer = String::new();
        timeout(Duration::from_secs(5), phone.read_to_string(&mut answer)).await.expect("it answers").unwrap();
        assert!(answer.ends_with("got it"));
    }
}
