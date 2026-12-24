//! Which user, and which Claude Code, is on the other end of a local connection.

use std::fs;
use std::net::{SocketAddr, SocketAddrV4};
use std::os::unix::fs::MetadataExt;

/// Hooks come without a token, so the system says who sent them. Where it
/// cannot tell, as outside Linux, everyone on this computer is accepted.
pub fn is_this_user(peer: SocketAddr) -> bool {
    let (SocketAddr::V4(peer), Ok(sockets), Ok(myself)) = (peer, fs::read_to_string("/proc/net/tcp"), fs::metadata("/proc/self")) else {
        return !cfg!(target_os = "linux");
    };
    owner(&sockets, peer) == Some(myself.uid())
}

/// The user of the socket bound to `address`, in the format of /proc/net/tcp.
fn owner(sockets: &str, address: SocketAddrV4) -> Option<u32> {
    let local = format!("{:08X}:{:04X}", u32::from_ne_bytes(address.ip().octets()), address.port());
    let fields = sockets.lines().map(|line| line.split_whitespace().collect::<Vec<_>>());
    fields.filter(|fields| fields.get(1) == Some(&local.as_str())).find_map(|fields| fields.get(7)?.parse().ok())
}

/// Whether another Claude Code started the one with this process id.
pub fn is_nested_claude(pid: u32) -> bool {
    let parent_of = |pid: u32| parent(&fs::read_to_string(format!("/proc/{pid}/stat")).ok()?);
    let ancestors = std::iter::successors(parent_of(pid), |pid| parent_of(*pid));
    ancestors.take_while(|pid| *pid > 1).any(|pid| fs::read_to_string(format!("/proc/{pid}/comm")).is_ok_and(|name| name.trim() == "claude"))
}

/// From /proc/<pid>/stat. The name before it may have spaces and parentheses.
fn parent(stat: &str) -> Option<u32> {
    stat.rsplit_once(") ")?.1.split(' ').nth(1)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{TcpListener, TcpStream};

    #[test]
    fn knows_who_connected() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let _client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        assert!(is_this_user(listener.accept().unwrap().1));

        let sockets = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode
   0: 0100007F:9C40 0100007F:2047 01 00000000:00000000 00:00000000 00000000  1001        0 1 1";
        if cfg!(target_endian = "little") {
            assert_eq!(owner(sockets, "127.0.0.1:40000".parse().unwrap()), Some(1001));
        }
        assert_eq!(owner(sockets, "127.0.0.1:40001".parse().unwrap()), None);
    }

    #[test]
    fn reads_the_parent_of_a_process() {
        assert_eq!(parent("12 (a) b) S 7 12 12"), Some(7));
        assert_eq!(parent("garbage"), None);
    }
}
