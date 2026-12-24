//! How busy this computer is.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

use serde::Serialize;
use tokio::process::Command;

/// Between the two looks that tell how fast something changes.
const SAMPLE: Duration = Duration::from_millis(700);
const SHOWN_PROCESSES: usize = 6;

#[derive(Debug, Serialize)]
pub struct Health {
    cpu_percent: f64,
    memory: Space,
    swap: Space,
    /// Bytes per second, through the network cards.
    received: u64,
    sent: u64,
    disks: Vec<Disk>,
    uptime_secs: u64,
    busiest: Vec<Process>,
    largest: Vec<Process>,
}

/// In bytes.
#[derive(Debug, PartialEq, Serialize)]
struct Space {
    used: u64,
    total: u64,
}

#[derive(Debug, PartialEq, Serialize)]
struct Disk {
    mount: String,
    #[serde(flatten)]
    space: Space,
}

#[derive(Debug, Clone, Serialize)]
struct Process {
    pid: u32,
    name: String,
    /// Of the whole computer.
    cpu_percent: f64,
    memory: u64,
}

struct Sample {
    at: Instant,
    /// In ticks: all of them, and those doing nothing.
    total: u64,
    idle: u64,
    network: (u64, u64),
    by_process: HashMap<u32, (String, u64)>,
}

// shortcut: reads /proc, so Linux only; replace it when the hub gets a macOS build.
pub async fn measure() -> io::Result<Health> {
    let before = sample()?;
    let disks = disks().await?;
    tokio::time::sleep(SAMPLE).await;
    let after = sample()?;
    let ticks = after.total.saturating_sub(before.total).max(1) as f64;
    let percent = |part: u64| part as f64 * 100.0 / ticks;
    let mut processes: Vec<Process> = after
        .by_process
        .iter()
        .map(|(pid, (name, ticks))| {
            let earlier = before.by_process.get(pid).map_or(*ticks, |(_, ticks)| *ticks);
            Process { pid: *pid, name: name.clone(), cpu_percent: percent(ticks.saturating_sub(earlier)), memory: memory_of(*pid) }
        })
        .collect();
    let mut top = |order: fn(&Process, &Process) -> std::cmp::Ordering| {
        processes.sort_by(order);
        processes.iter().take(SHOWN_PROCESSES).cloned().collect()
    };
    let secs = after.at.duration_since(before.at).as_secs_f64();
    let speed = |before: u64, after: u64| (after.saturating_sub(before) as f64 / secs) as u64;
    let memory = fs::read_to_string("/proc/meminfo")?;
    let uptime = fs::read_to_string("/proc/uptime")?;
    Ok(Health {
        cpu_percent: (100.0 - percent(after.idle.saturating_sub(before.idle))).max(0.0),
        memory: space(&memory, "MemTotal", "MemAvailable"),
        swap: space(&memory, "SwapTotal", "SwapFree"),
        received: speed(before.network.0, after.network.0),
        sent: speed(before.network.1, after.network.1),
        disks,
        uptime_secs: uptime.split('.').next().and_then(|secs| secs.parse().ok()).unwrap_or_default(),
        busiest: top(|a, b| b.cpu_percent.total_cmp(&a.cpu_percent)),
        largest: top(|a, b| b.memory.cmp(&a.memory)),
    })
}

fn sample() -> io::Result<Sample> {
    let (total, idle) = cpu_ticks(&fs::read_to_string("/proc/stat")?);
    let pids = fs::read_dir("/proc")?.flatten().filter_map(|entry| entry.file_name().to_str()?.parse::<u32>().ok());
    let by_process = pids.filter_map(|pid| Some((pid, process_ticks(&fs::read_to_string(format!("/proc/{pid}/stat")).ok()?)?))).collect();
    // Not the virtual ones: what goes through Tailscale or Docker would count twice.
    let is_card = |name: &str| Path::new("/sys/class/net").join(name).join("device").exists();
    let network = network_bytes(&fs::read_to_string("/proc/net/dev")?, is_card);
    Ok(Sample { at: Instant::now(), total, idle, network, by_process })
}

fn cpu_ticks(stat: &str) -> (u64, u64) {
    let first = stat.lines().next().unwrap_or_default();
    // The last two, of virtual machines, are already in the first ones.
    let ticks: Vec<u64> = first.split_whitespace().skip(1).take(8).filter_map(|ticks| ticks.parse().ok()).collect();
    let idle = ticks.iter().skip(3).take(2).sum();
    (ticks.iter().sum(), idle)
}

/// The name may have spaces and parentheses.
fn process_ticks(stat: &str) -> Option<(String, u64)> {
    let (start, rest) = stat.rsplit_once(')')?;
    let mut fields = rest.split_whitespace().skip(11);
    let ticks = fields.next()?.parse::<u64>().ok()? + fields.next()?.parse::<u64>().ok()?;
    Some((start.split_once('(')?.1.into(), ticks))
}

fn memory_of(pid: u32) -> u64 {
    let status = fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
    kilobytes(&status, "VmRSS").unwrap_or_default()
}

/// Of a line such as "MemTotal:  32768 kB", in bytes.
fn kilobytes(text: &str, name: &str) -> Option<u64> {
    let value = text.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(':'))?;
    Some(value.split_whitespace().next()?.parse::<u64>().ok()? * 1024)
}

fn space(text: &str, total: &str, free: &str) -> Space {
    let read = |name: &str| kilobytes(text, name).unwrap_or_default();
    Space { used: read(total).saturating_sub(read(free)), total: read(total) }
}

fn network_bytes(table: &str, is_card: impl Fn(&str) -> bool) -> (u64, u64) {
    let cards = table.lines().filter_map(|line| line.split_once(':')).filter(|(name, _)| is_card(name.trim()));
    cards.fold((0, 0), |(received, sent), (_, numbers)| {
        let numbers: Vec<u64> = numbers.split_whitespace().filter_map(|number| number.parse().ok()).collect();
        (received + numbers.first().unwrap_or(&0), sent + numbers.get(8).unwrap_or(&0))
    })
}

/// The ones of the system and of the user's files.
async fn disks() -> io::Result<Vec<Disk>> {
    let home = std::env::home_dir().unwrap_or_else(|| "/".into());
    let output = Command::new("df").args(["--block-size=1", "--output=used,avail,target", "/"]).arg(home).output().await?;
    Ok(parse_disks(&String::from_utf8_lossy(&output.stdout)))
}

fn parse_disks(table: &str) -> Vec<Disk> {
    let read = |line: &str| {
        let mut fields = line.split_whitespace();
        let (used, available) = (fields.next()?.parse::<u64>().ok()?, fields.next()?.parse::<u64>().ok()?);
        Some(Disk { mount: fields.collect::<Vec<_>>().join(" "), space: Space { used, total: used + available } })
    };
    let mut disks: Vec<Disk> = table.lines().filter_map(read).collect();
    disks.dedup();
    disks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_system_files() {
        assert_eq!(cpu_ticks("cpu  10 0 5 80 5 0 0 0 7 0\ncpu0 1"), (100, 85));
        assert_eq!(process_ticks("7 (a (b) c) S 1 2 3 4 5 6 7 8 9 10 30 12 0"), Some(("a (b) c".into(), 42)));
        assert_eq!(space("MemTotal: 10 kB\nMemAvailable:  4 kB", "MemTotal", "MemAvailable"), Space { used: 6144, total: 10240 });
        let table = "Inter-| Receive\n lo: 9 0 0 0 0 0 0 0 9 0\n eth0: 5 0 0 0 0 0 0 0 7 0";
        assert_eq!(network_bytes(table, |name| name == "eth0"), (5, 7));
        assert_eq!(parse_disks(" Used Avail Mounted on\n 30 70 /\n 30 70 /").len(), 1);
    }

    #[tokio::test]
    async fn measures_this_computer() {
        let health = measure().await.unwrap();
        assert!((0.0..=100.0).contains(&health.cpu_percent) && health.memory.total > health.memory.used);
        assert!(!health.disks.is_empty() && !health.largest.is_empty() && health.largest[0].memory > 0);
    }
}
