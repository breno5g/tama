//! Which user of this computer is on the other end of a local connection.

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
}
