//! Whether the user is at this computer right now.

use std::time::Duration;

use tokio::process::Command;

const IN_USE: Duration = Duration::from_secs(60);

/// Someone touched the keyboard or the mouse a moment ago. `false` when the
/// desktop does not tell: a needless notification beats a missing one.
// shortcut: asks GNOME only; add the equivalent when the hub runs under another desktop.
pub async fn is_in_use() -> bool {
    let idle_monitor = "org.gnome.Mutter.IdleMonitor";
    let output = Command::new("busctl")
        .args(["--user", "--timeout=2", "call", idle_monitor, "/org/gnome/Mutter/IdleMonitor/Core", idle_monitor, "GetIdletime"])
        .output()
        .await;
    output.ok().and_then(|output| parse_idle(&String::from_utf8_lossy(&output.stdout))).is_some_and(|idle| idle < IN_USE)
}

fn parse_idle(reply: &str) -> Option<Duration> {
    reply.trim().strip_prefix("t ")?.parse().ok().map(Duration::from_millis)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_idle_time() {
        assert_eq!(parse_idle("t 636189\n"), Some(Duration::from_millis(636_189)));
        assert_eq!(parse_idle(""), None);
    }
}
