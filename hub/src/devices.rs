//! Who may use the hub: each paired device has a token of its own, so one can
//! be cut off without the others. There is also a shared token, for scripts
//! and for this computer's own commands.

use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use axum::body::{Body, BodyDataStream, Bytes};
use serde::{Deserialize, Serialize};
use tokio::sync::watch;
use tokio_stream::Stream;

use crate::http::epoch_secs;
use crate::random_hex;

const CODE_TTL: Duration = Duration::from_secs(10 * 60);
const SEEN_PRECISION_SECS: u64 = 60 * 60;
const NAME_CHARS: usize = 60;
pub const SHARED: &str = "shared";

#[derive(Debug, Clone, PartialEq)]
pub enum Caller {
    Shared(String),
    Device(String),
    /// Read from a QR code: only good for becoming a device, once.
    Code(String),
}

#[derive(Debug, Clone, Deserialize, Serialize)]
struct Device {
    id: String,
    name: String,
    token: String,
    paired_at: u64,
    seen_at: u64,
    /// Whether it gets notices; unknown until it first asks for them, as browsers never do.
    #[serde(default)]
    has_notices: Option<bool>,
    /// What happened before, while they were off, is not news.
    #[serde(default)]
    hears_from: u64,
}

#[derive(Debug, Serialize)]
pub struct DeviceView {
    id: String,
    name: String,
    paired_at: Option<u64>,
    seen_at: Option<u64>,
    is_connected: bool,
    is_you: bool,
    has_notices: Option<bool>,
}

struct Access {
    shared: String,
    devices: Vec<Device>,
    codes: Vec<(String, Instant)>,
    /// Requests being served, by device id.
    open: HashMap<String, usize>,
}

pub struct Devices {
    dir: PathBuf,
    access: Mutex<Access>,
    revoked: watch::Sender<()>,
}

impl Devices {
    pub fn load(dir: PathBuf) -> io::Result<Arc<Self>> {
        let shared = load_or_create_shared(&dir)?;
        let devices = match fs::read(devices_path(&dir)) {
            // Never replaced by an empty list: that would cut everyone off.
            Ok(saved) => serde_json::from_slice(&saved).map_err(|e| io::Error::other(format!("{}: {e}", devices_path(&dir).display())))?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => vec![],
            Err(e) => return Err(e),
        };
        let access = Access { shared, devices, codes: vec![], open: HashMap::new() };
        Ok(Arc::new(Devices { dir, access: Mutex::new(access), revoked: watch::Sender::new(()) }))
    }

    fn access(&self) -> MutexGuard<'_, Access> {
        self.access.lock().expect("devices lock poisoned")
    }

    pub fn identify(&self, token: &str) -> Option<Caller> {
        let access = self.access();
        if is_same_secret(token, &access.shared) {
            return Some(Caller::Shared(token.into()));
        }
        if let Some(device) = access.devices.iter().find(|device| is_same_secret(token, &device.token)) {
            return Some(Caller::Device(device.id.clone()));
        }
        let mut codes = access.codes.iter().filter(|(_, at)| at.elapsed() < CODE_TTL);
        codes.any(|(code, _)| is_same_secret(token, code)).then(|| Caller::Code(token.into()))
    }

    fn is_allowed(&self, caller: &Caller) -> bool {
        match caller {
            Caller::Shared(token) => self.access().shared == *token,
            Caller::Device(id) => self.access().devices.iter().any(|device| device.id == *id),
            Caller::Code(_) => true,
        }
    }

    pub fn new_code(&self) -> String {
        let code = random_hex(32);
        let mut access = self.access();
        access.codes.retain(|(_, at)| at.elapsed() < CODE_TTL);
        access.codes.push((code.clone(), Instant::now()));
        code
    }

    /// The token of the caller as a device. One that already is a device keeps its own.
    pub fn register(&self, caller: &Caller, name: &str) -> io::Result<String> {
        let mut access = self.access();
        if let Caller::Device(id) = caller {
            let device = access.devices.iter().find(|device| device.id == *id);
            return device.map(|device| device.token.clone()).ok_or_else(|| io::Error::other("revoked"));
        }
        if let Caller::Code(code) = caller {
            let unused = access.codes.len();
            access.codes.retain(|(each, _)| each != code);
            if access.codes.len() == unused {
                return Err(io::Error::other("used_code"));
            }
        }
        let now = epoch_secs();
        let name = name.trim().chars().filter(|c| !c.is_control()).take(NAME_CHARS).collect();
        let device = Device { id: random_hex(4), name, token: random_hex(32), paired_at: now, seen_at: now, has_notices: None, hears_from: 0 };
        let token = device.token.clone();
        access.devices.push(device);
        if let Err(e) = self.save(&access) {
            access.devices.pop();
            return Err(e);
        }
        Ok(token)
    }

    pub fn list(&self, caller: &Caller) -> Vec<DeviceView> {
        let access = self.access();
        let is_connected = |id: &str| access.open.get(id).is_some_and(|open| *open > 0);
        let mut devices: Vec<DeviceView> = access.devices.iter().map(|device| DeviceView {
            id: device.id.clone(),
            name: device.name.clone(),
            paired_at: Some(device.paired_at),
            seen_at: Some(device.seen_at),
            is_connected: is_connected(&device.id),
            is_you: *caller == Caller::Device(device.id.clone()),
            has_notices: device.has_notices,
        }).collect();
        devices.sort_by_key(|device| std::cmp::Reverse(device.seen_at));
        let is_you = matches!(caller, Caller::Shared(_));
        // Its own listing would always count as one connection.
        let others = access.open.get(SHARED).map_or(0, |open| open.saturating_sub(usize::from(is_you)));
        devices.push(DeviceView {
            id: SHARED.into(),
            name: String::new(),
            paired_at: None,
            seen_at: None,
            is_connected: others > 0,
            is_you,
            has_notices: None,
        });
        devices
    }

    /// From when on the caller hears; `None` while its notices are off.
    pub fn hears_from(&self, caller: &Caller) -> Option<u64> {
        let Caller::Device(id) = caller else { return Some(0) };
        let access = self.access();
        let device = access.devices.iter().find(|device| device.id == *id)?;
        device.has_notices.unwrap_or(true).then_some(device.hears_from)
    }

    /// The device can show notices, so it makes sense to turn them off.
    pub fn note_listener(&self, caller: &Caller) -> io::Result<()> {
        let Caller::Device(id) = caller else { return Ok(()) };
        let is_new = self.access().devices.iter().any(|device| device.id == *id && device.has_notices.is_none());
        if is_new { self.set_notices(id, true).map(drop) } else { Ok(()) }
    }

    pub fn set_notices(&self, id: &str, is_on: bool) -> io::Result<bool> {
        let mut access = self.access();
        let Some(index) = access.devices.iter().position(|device| device.id == id) else { return Ok(false) };
        let before = access.devices[index].clone();
        let device = &mut access.devices[index];
        if is_on && device.has_notices == Some(false) {
            device.hears_from = epoch_secs();
        }
        device.has_notices = Some(is_on);
        if let Err(e) = self.save(&access) {
            access.devices[index] = before;
            return Err(e);
        }
        Ok(true)
    }

    /// Cuts a device off, also from what it has open. The shared token is replaced.
    pub fn revoke(&self, id: &str) -> io::Result<bool> {
        let mut access = self.access();
        if id == SHARED {
            let token = random_hex(32);
            write_secret(&shared_path(&self.dir), token.as_bytes())?;
            access.shared = token;
        } else {
            let Some(index) = access.devices.iter().position(|device| device.id == id) else { return Ok(false) };
            let device = access.devices.remove(index);
            if let Err(e) = self.save(&access) {
                access.devices.insert(index, device);
                return Err(e);
            }
        }
        drop(access);
        self.revoked.send_replace(());
        Ok(true)
    }

    /// Ends when the caller is cut off.
    pub async fn revoked(&self, caller: Caller) {
        let mut revocations = self.revoked.subscribe();
        while self.is_allowed(&caller) && revocations.changed().await.is_ok() {}
    }

    fn save(&self, access: &Access) -> io::Result<()> {
        write_secret(&devices_path(&self.dir), &serde_json::to_vec_pretty(&access.devices)?)
    }

    pub fn start_use(self: &Arc<Self>, caller: Caller) -> Use {
        let id = match &caller {
            Caller::Shared(_) => SHARED.into(),
            Caller::Device(id) => id.clone(),
            Caller::Code(_) => String::new(),
        };
        self.note(&id, 1);
        Use { devices: self.clone(), caller, id }
    }

    /// Counts a request that starts or ends, and when the device was last here.
    fn note(&self, id: &str, change: isize) {
        let mut access = self.access();
        let open = access.open.entry(id.into()).or_default();
        *open = open.saturating_add_signed(change);
        let now = epoch_secs();
        let Some(device) = access.devices.iter_mut().find(|device| device.id == id) else { return };
        let is_old = now.saturating_sub(device.seen_at) > SEEN_PRECISION_SECS;
        if is_old {
            device.seen_at = now;
            if let Err(e) = self.save(&access) {
                eprintln!("devices: {e}");
            }
        }
    }
}

/// A request being served, until its whole answer was sent.
pub struct Use {
    devices: Arc<Devices>,
    caller: Caller,
    id: String,
}

impl Drop for Use {
    fn drop(&mut self) {
        self.devices.note(&self.id, -1);
    }
}

impl Use {
    /// The same answer, which ends early if the caller is cut off.
    pub fn guard(self, body: Body) -> Body {
        let (devices, caller) = (self.devices.clone(), self.caller.clone());
        let revoked = async move { devices.revoked(caller).await };
        Body::from_stream(Guarded { body: body.into_data_stream(), revoked: Box::pin(revoked), _use: self })
    }
}

struct Guarded {
    body: BodyDataStream,
    revoked: Pin<Box<dyn Future<Output = ()> + Send>>,
    _use: Use,
}

impl Stream for Guarded {
    type Item = Result<Bytes, axum::Error>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        if self.revoked.as_mut().poll(context).is_ready() {
            return Poll::Ready(None);
        }
        Pin::new(&mut self.body).poll_next(context)
    }
}

// Constant time, so the response does not reveal how much of a guess matched.
fn is_same_secret(sent: &str, expected: &str) -> bool {
    sent.len() == expected.len()
        && sent.bytes().zip(expected.bytes()).fold(0, |diff, (a, b)| diff | (a ^ b)) == 0
}

fn shared_path(dir: &Path) -> PathBuf {
    dir.join("hub-token")
}

fn devices_path(dir: &Path) -> PathBuf {
    dir.join("hub-devices.json")
}

pub fn load_or_create_shared(dir: &Path) -> io::Result<String> {
    let path = shared_path(dir);
    match fs::read_to_string(&path) {
        Ok(token) if !token.trim().is_empty() => Ok(token.trim().into()),
        // An empty token would accept an empty "Bearer ".
        Ok(_) => Err(io::Error::other(format!("{} is empty; delete it and try again", path.display()))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let token = random_hex(32);
            fs::create_dir_all(dir)?;
            write_secret(&path, token.as_bytes())?;
            Ok(token)
        }
        Err(e) => Err(e),
    }
}

/// Whole or not at all, and only for this user.
fn write_secret(path: &Path, content: &[u8]) -> io::Result<()> {
    let partial = path.with_extension(format!("{}.tmp", random_hex(4)));
    let mut file = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&partial)?;
    file.write_all(content).and_then(|()| file.sync_all()).and_then(|()| fs::rename(&partial, path)).inspect_err(|_| {
        let _ = fs::remove_file(&partial);
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use tokio_stream::StreamExt;

    #[test]
    fn compares_secrets() {
        assert!(is_same_secret("abc", "abc"));
        for wrong in ["", "ab", "abd", "abcd"] {
            assert!(!is_same_secret(wrong, "abc"));
        }
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tama-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn pairs_each_device_once_and_remembers_it() {
        let dir = temp_dir("devices");
        let devices = Devices::load(dir.clone()).unwrap();
        let code = devices.new_code();
        let caller = devices.identify(&code).unwrap();
        assert_eq!(caller, Caller::Code(code.clone()));
        let token = devices.register(&caller, " Phone\n ").unwrap();
        assert_eq!(devices.identify(&code), None, "a code works once");
        assert!(devices.register(&caller, "again").is_err());
        assert_eq!(devices.identify(""), None);

        let devices = Devices::load(dir.clone()).unwrap();
        let phone = devices.identify(&token).unwrap();
        assert_eq!(devices.register(&phone, "other").unwrap(), token, "it already is a device");
        let listed = devices.list(&phone);
        assert_eq!((listed.len(), listed[0].name.as_str(), listed[0].is_you), (2, "Phone", true));
        let mode = |path: PathBuf| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!((mode(devices_path(&dir)), mode(shared_path(&dir))), (0o600, 0o600));

        fs::write(devices_path(&dir), "broken").unwrap();
        assert!(Devices::load(dir.clone()).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn cuts_off_only_what_was_revoked() {
        let dir = temp_dir("revoke");
        let devices = Devices::load(dir.clone()).unwrap();
        let shared = devices.identify(&load_or_create_shared(&dir).unwrap()).unwrap();
        let token = devices.register(&shared, "Tablet").unwrap();
        let tablet = devices.identify(&token).unwrap();
        let Caller::Device(id) = tablet.clone() else { panic!("not a device") };

        let endless = |caller: &Caller| {
            let body = Body::from_stream(tokio_stream::pending::<Result<Bytes, axum::Error>>());
            devices.start_use(caller.clone()).guard(body).into_data_stream()
        };
        let (mut of_tablet, mut of_shared) = (endless(&tablet), endless(&shared));
        assert!(devices.list(&shared)[0].is_connected);
        let cut = tokio::spawn(async move { of_tablet.next().await.is_none() });
        tokio::task::yield_now().await;
        assert!(devices.revoke(&id).unwrap());
        assert!(tokio::time::timeout(Duration::from_secs(1), cut).await.unwrap().unwrap());
        assert_eq!(devices.identify(&token), None);
        assert!(!devices.revoke(&id).unwrap());

        assert!(tokio::time::timeout(Duration::from_millis(20), of_shared.next()).await.is_err(), "still open");
        devices.revoke(SHARED).unwrap();
        assert!(tokio::time::timeout(Duration::from_secs(1), of_shared.next()).await.unwrap().is_none());
        assert!(!devices.is_allowed(&shared));
        assert!(devices.identify(&load_or_create_shared(&dir).unwrap()).is_some());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn turns_the_notices_of_one_device_off() {
        let dir = std::env::temp_dir().join(format!("tama-notices-{}", std::process::id()));
        let devices = Devices::load(dir.clone()).unwrap();
        let pair = |name: &str| devices.identify(&devices.register(&Caller::Shared(String::new()), name).unwrap()).unwrap();
        let (phone, browser) = (pair("phone"), pair("browser"));
        let Caller::Device(id) = &phone else { panic!("not a device") };
        devices.note_listener(&phone).unwrap();
        let of = |devices: &Devices, name: &str| devices.list(&phone).into_iter().find(|device| device.name == name).unwrap().has_notices;
        assert_eq!((of(&devices, "phone"), of(&devices, "browser")), (Some(true), None));

        assert!(devices.set_notices(id, false).unwrap() && !devices.set_notices("other", false).unwrap());
        devices.note_listener(&phone).unwrap();
        let devices = Devices::load(dir.clone()).unwrap();
        assert_eq!((devices.hears_from(&phone), devices.hears_from(&browser)), (None, Some(0)));
        devices.set_notices(id, true).unwrap();
        assert!(devices.hears_from(&phone).is_some_and(|since| since > 0));
        fs::remove_dir_all(dir).unwrap();
    }
}
