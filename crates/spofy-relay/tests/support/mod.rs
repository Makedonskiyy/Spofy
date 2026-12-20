use std::net::UdpSocket;
use std::time::Duration;

// A tunnel or packet filter may permit ::1 binds but silently discard every datagram.
// Check independently of the relay. A relay timeout must never trigger this fallback.
pub fn ipv6_loopback() -> bool {
    fn check() -> std::io::Result<bool> {
        let tx = UdpSocket::bind("[::1]:0")?;
        let rx = UdpSocket::bind("[::1]:0")?;
        rx.set_read_timeout(Some(Duration::from_millis(150)))?;
        for i in 1..=3 {
            tx.send_to(&[i], rx.local_addr()?)?;
            let mut buf = [0; 1];
            match rx.recv_from(&mut buf) {
                Ok((1, addr)) if addr == tx.local_addr()? && buf == [i] => return Ok(true),
                Err(e)
                    if !matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    return Err(e);
                }
                _ => {}
            }
        }
        Ok(false)
    }
    let result = check();
    if matches!(result, Ok(true)) {
        return true;
    }
    assert!(
        std::env::var_os("GITHUB_ACTIONS").is_none(),
        "CI requires real IPv6 loopback: {result:?}"
    );
    eprintln!(
        "No IPv6 UDP loopback ({result:?}). Testing IPv4 fallback, IPv6 forwarding unverified."
    );
    false
}
