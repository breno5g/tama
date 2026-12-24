//! Keeps the hub running as a systemd user service.

use std::fs;
use std::io;
use std::net::{Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};
use std::process::Command;

const UNIT: &str = "tama-hub.service";

fn unit_path() -> io::Result<PathBuf> {
    let config = match std::env::var_os("XDG_CONFIG_HOME") {
        Some(dir) => PathBuf::from(dir),
        None => std::env::home_dir().ok_or_else(|| io::Error::other("no home directory"))?.join(".config"),
    };
    Ok(config.join("systemd/user").join(UNIT))
}

fn unit(program: &Path, port: u16) -> String {
    let program = program.display().to_string().replace('\\', "\\\\").replace('"', "\\\"").replace('%', "%%");
    format!(
        "[Unit]
Description=tama hub

[Service]
ExecStart=\"{program}\"
Environment=TAMA_HUB_PORT={port}
Restart=always
RestartSec=5

[Install]
WantedBy=default.target
"
    )
}

fn systemctl(args: &[&str]) -> io::Result<()> {
    let status = Command::new("systemctl").arg("--user").args(args).status()?;
    if status.success() { Ok(()) } else { Err(io::Error::other(format!("systemctl {} failed", args.join(" ")))) }
}

/// Whether installing again would run something else: the unit has another
/// program or port, or the program was replaced after it started.
pub fn is_outdated(port: u16) -> bool {
    let installed = unit_path().and_then(fs::read_to_string).ok();
    let expected = std::env::current_exe().ok().map(|program| unit(&program, port));
    let pid = Command::new("systemctl").args(["--user", "show", "--property=MainPID", "--value", UNIT]).output();
    let pid = pid.map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string()).unwrap_or_default();
    let running = fs::read_link(format!("/proc/{pid}/exe"));
    installed != expected || running.is_ok_and(|program| program.to_string_lossy().ends_with(" (deleted)"))
}

pub fn is_active() -> bool {
    Command::new("systemctl").args(["--user", "is-active", "--quiet", UNIT]).status().is_ok_and(|status| status.success())
}

pub fn install(port: u16) -> io::Result<()> {
    if !is_active() {
        TcpListener::bind((Ipv4Addr::LOCALHOST, port))
            .map_err(|e| io::Error::other(format!("port {port} is taken ({e}); stop the hub that is running first")))?;
    }
    let program = std::env::current_exe()?;
    let path = unit_path()?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(&path, unit(&program, port))?;
    systemctl(&["daemon-reload"])?;
    systemctl(&["enable", UNIT])?;
    systemctl(&["restart", UNIT])?;
    println!("running {} at every login; logs: journalctl --user -u tama-hub", program.display());
    Ok(())
}

pub fn uninstall() -> io::Result<()> {
    let path = unit_path()?;
    if !path.exists() {
        println!("the service is not installed");
        return Ok(());
    }
    systemctl(&["disable", "--now", UNIT])?;
    fs::remove_file(&path)?;
    systemctl(&["daemon-reload"])?;
    println!("service removed");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_the_program_path() {
        let unit = unit(Path::new("/home/a b/100%/tama-hub"), 8263);
        assert!(unit.contains("ExecStart=\"/home/a b/100%%/tama-hub\"\n"));
        assert!(unit.contains("TAMA_HUB_PORT=8263\n"));
    }
}
