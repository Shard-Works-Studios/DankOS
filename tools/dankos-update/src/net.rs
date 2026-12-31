use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

pub fn is_online() -> bool {
    if std::env::var("DANKOS_UPDATE_OFFLINE").ok().as_deref() == Some("1") {
        return false;
    }
    if std::env::var("DANKOS_UPDATE_ONLINE").ok().as_deref() == Some("1") {
        return true;
    }
    probe("archlinux.org:443") || probe("geo.mirror.pkgbuild.com:443") || probe("1.1.1.1:443")
}

fn probe(addr: &str) -> bool {
    let Ok(mut addrs) = addr.to_socket_addrs() else {
        return false;
    };
    addrs.any(|sock| TcpStream::connect_timeout(&sock, Duration::from_secs(3)).is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_override_wins() {
        std::env::set_var("DANKOS_UPDATE_OFFLINE", "1");
        std::env::remove_var("DANKOS_UPDATE_ONLINE");
        assert!(!is_online());
        std::env::remove_var("DANKOS_UPDATE_OFFLINE");
    }
}
