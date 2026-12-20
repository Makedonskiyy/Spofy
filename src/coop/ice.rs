//! ICE for short-code rooms. MYRL carries targeted signalling and is always the
//! fallback data path. The game socket must stay bound throughout negotiation.
use super::*;
use is::stun::{StunMessage, StunPacket};
use is::{Candidate, IceAgent, IceAgentEvent, IceCreds, Protocol};

const MAGIC: &[u8; 5] = b"SICE\x01";
const OFFER: usize = MAGIC.len() + 24 + 8;
const RETRY: Duration = Duration::from_secs(12);

// Resolve the outgoing interface once on the join worker. The temporary socket
// never sends anything. All actual checks use the gameplay port.
pub(super) fn base(relay: SocketAddr, port: u16) -> Option<SocketAddr> {
    let probe = UdpSocket::bind(if relay.is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    })
    .ok()?;
    probe.connect(relay).ok()?;
    let mut addr = probe.local_addr().ok()?;
    addr.set_port(port);
    Some(addr)
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Token([u8; 24]);

impl Token {
    fn creds(self) -> IceCreds {
        fn hex(bytes: &[u8]) -> String {
            use std::fmt::Write;
            let mut s = String::with_capacity(bytes.len() * 2);
            for b in bytes {
                write!(s, "{b:02x}").unwrap();
            }
            s
        }
        IceCreds {
            ufrag: hex(&self.0[..8]),
            pass: hex(&self.0[8..]),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Offer {
    token: Token,
    ack: [u8; 8],
}

impl Offer {
    pub(super) fn parse(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != OFFER || !bytes.starts_with(MAGIC) {
            return None;
        }
        let token = Token(bytes[5..29].try_into().ok()?);
        if token.0[..8] == [0; 8] || token.0[8..] == [0; 16] {
            return None;
        }
        Some(Self {
            token,
            ack: bytes[29..].try_into().ok()?,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Paths {
    base: SocketAddr,
    public: SocketAddr,
    remote: Option<SocketAddr>,
    lan: Option<SocketAddr>,
}

impl Paths {
    fn agent(&self, local: Token, remote: Token, controlling: bool) -> IceAgent {
        let mut a = IceAgent::new(local.creds());
        a.set_controlling(controlling);
        a.set_max_candidate_pairs(8);
        a.set_remote_credentials(remote.creds());
        if let Ok(c) = Candidate::host(self.base, Protocol::Udp) {
            a.add_local_candidate(c);
        }
        if self.public != self.base
            && let Ok(c) = Candidate::server_reflexive(self.public, self.base, Protocol::Udp)
        {
            a.add_local_candidate(c);
        }
        if let Some(lan) = self.lan
            && let Ok(c) = Candidate::host(lan, Protocol::Udp)
        {
            a.add_remote_candidate(c);
        }
        if let Some(addr) = self.remote
            && Some(addr) != self.lan
            && let Ok(c) =
                Candidate::server_reflexive(addr, self.lan.unwrap_or(addr), Protocol::Udp)
        {
            a.add_remote_candidate(c);
        }
        a
    }
}

pub(super) struct Link {
    local: Token,
    remote: Option<Token>,
    next_offer: Instant,
    attempts: u8,
    acknowledged: bool,
    controlling: bool,
    paths: Paths,
    agent: Option<IceAgent>,
    wake: Instant,
    retry: Option<Instant>,
    selected: Option<SocketAddr>,
}

impl Link {
    fn new(paths: Paths, controlling: bool, now: Instant) -> Option<Box<Self>> {
        let mut local = Token([0; 24]);
        getrandom::fill(&mut local.0).ok()?;
        Some(Box::new(Self {
            local,
            remote: None,
            next_offer: now,
            attempts: 0,
            acknowledged: false,
            controlling,
            paths,
            agent: None,
            wake: now,
            retry: None,
            selected: None,
        }))
    }

    fn offer(&mut self, now: Instant) -> Option<[u8; OFFER]> {
        // A successful binding exchange also proves receipt of both tokens,
        // even when an explicit acknowledgement was lost.
        if self.acknowledged
            || now < self.next_offer
            || self.attempts >= 6
            || self
                .agent
                .as_ref()
                .is_some_and(|a| a.state().is_connected())
        {
            return None;
        }
        self.next_offer = now + Duration::from_millis(250 << self.attempts.min(3));
        self.attempts += 1;
        let mut buf = [0; OFFER];
        buf[..5].copy_from_slice(MAGIC);
        buf[5..29].copy_from_slice(&self.local.0);
        if let Some(remote) = self.remote {
            buf[29..].copy_from_slice(&remote.0[..8]);
        }
        Some(buf)
    }

    fn receive_offer(&mut self, offer: Offer, now: Instant) {
        if let Some(remote) = self.remote {
            // Credentials are scoped to one pair for its lifetime. Delayed
            // offers from another generation must not replace a live pair.
            if remote != offer.token {
                return;
            }
            if offer.ack == self.local.0[..8] {
                self.acknowledged = true;
            }
        } else {
            self.remote = Some(offer.token);
            self.next_offer = now;
            self.attempts = 0;
            self.restart(now);
        }
    }

    fn restart(&mut self, now: Instant) {
        self.selected = None;
        self.retry = None;
        self.wake = now;
        self.agent = self
            .remote
            .map(|r| self.paths.agent(self.local, r, self.controlling));
    }

    pub(super) fn fallback(&mut self, now: Instant) {
        self.selected = None;
        self.retry = Some(now + RETRY);
        self.agent = None;
    }

    fn drive(&mut self, now: Instant, mut send: impl FnMut(SocketAddr, &[u8])) {
        if self.retry.is_some_and(|at| now >= at) {
            self.restart(now);
        }
        if now < self.wake {
            return;
        }
        let Some(a) = self.agent.as_mut() else { return };
        a.handle_timeout(now);
        for _ in 0..4 {
            let Some(tx) = a.poll_transmit() else { break };
            send(tx.destination, &tx.contents);
        }
        while let Some(event) = a.poll_event() {
            match event {
                IceAgentEvent::NominatedSend { destination, .. } => {
                    self.selected = Some(destination)
                }
                IceAgentEvent::IceConnectionStateChange(state) if state.is_disconnected() => {
                    self.fallback(now);
                    return;
                }
                _ => {}
            }
        }
        self.wake = a.poll_timeout().unwrap_or(now + Duration::from_millis(100));
    }

    fn accept(&mut self, now: Instant, src: SocketAddr, message: StunMessage<'_>) -> bool {
        let Some(agent) = self.agent.as_mut() else {
            return false;
        };
        if agent.handle_packet(
            now,
            StunPacket {
                proto: Protocol::Udp,
                source: src,
                destination: self.paths.base,
                message,
            },
        ) {
            self.wake = now;
            true
        } else {
            false
        }
    }
}

pub(super) fn negotiated(peer: &RemotePeer) -> bool {
    peer.ice.as_ref().is_some_and(|l| l.remote.is_some())
}

pub(super) fn is_stun(bytes: &[u8]) -> bool {
    bytes.len() >= 20 && bytes[0] & 0xc0 == 0 && bytes[4..8] == [0x21, 0x12, 0xa4, 0x42]
}

pub(super) fn receive(peers: &mut [RemotePeer], now: Instant, src: SocketAddr, data: &[u8]) {
    let Ok(msg) = StunMessage::parse(data) else {
        return;
    };
    for peer in peers {
        if let Some(link) = peer.ice.as_mut()
            && link.paths.base.is_ipv4() == src.is_ipv4()
            // handle_packet validates the ICE username, transaction and integrity.
            && link.accept(now, src, msg)
        {
            return;
        }
    }
}

fn routes(base: SocketAddr, public: SocketAddr, peer: &RemotePeer) -> Paths {
    let remote = peer
        .punch_public_addr
        .filter(|a| a.is_ipv4() == base.is_ipv4() && a.port() != 0);
    // LAN candidates are useful behind one NAT. Never take arbitrary IPs from the signalling payload.
    let lan = peer.punch_lan_addr.filter(|a| {
        remote.is_some_and(|r| r.ip() == public.ip())
            && a.is_ipv4() == base.is_ipv4()
            && a.port() != 0
            && is_lan_or_vpn_ip(a.ip())
            && a.ip().is_loopback() == base.ip().is_loopback()
            && *a != base
    });
    Paths {
        base,
        public,
        remote,
        lan,
    }
}

// STUN control bypasses the state queue like other control traffic. No extra
// thread, timer service or per-frame socket creation is needed.
pub(super) fn drive(rt: &mut CoopRuntime, now: Instant, offers: &[(u32, Offer)]) {
    let (Some(base), Some(relay), Some(public)) = (
        rt.ice_base,
        rt.relay_addr,
        rt.local_public_addr.to_socket_addr(),
    ) else {
        return;
    };
    if rt.room_code.is_zero() || rt.is_dedicated_server {
        return;
    }
    let send = |dst, bytes: &[u8]| {
        send_socket(rt.socket.as_ref(), rt.ipv4_socket.as_ref(), bytes, dst);
    };
    for peer in &mut rt.peers {
        let id = peer.peer_id;
        if id == 0 || id == rt.local_peer_id {
            continue;
        }
        let paths = routes(base, public, peer);
        if peer.ice.is_none() {
            peer.ice = Link::new(paths, rt.local_peer_id > id, now);
        }
        let Some(link) = peer.ice.as_mut() else {
            continue;
        };
        if paths != link.paths {
            link.paths = paths;
            link.restart(now);
        }
        for (_, offer) in offers.iter().filter(|(pid, _)| *pid == id) {
            link.receive_offer(*offer, now);
        }
        if let Some(payload) = link.offer(now) {
            let msg = RelayMessage::RelayForward {
                room_code: rt.room_code,
                sender_peer_id: rt.local_peer_id,
                target_peer_id: id,
                payload: payload.to_vec(),
            }
            .encode();
            send(relay, &msg);
        }
        if link.remote.is_none() {
            continue;
        }
        link.drive(now, send);
        let chosen = link.selected.filter(|_| {
            link.agent
                .as_ref()
                .is_some_and(|a| a.state().is_connected())
        });
        if let Some(addr) = chosen {
            if !peer.direct_verified || peer.addr != addr {
                peer.addr = addr;
                peer.direct_verified = true;
                peer.last_direct_rx = Some(now);
                peer.pending_direct_ping = None;
                peer.rtt_ms = link
                    .agent
                    .as_ref()
                    .and_then(IceAgent::nominated_pair_rtt)
                    .map_or(0, |t| t.as_millis().clamp(1, 9999) as u16);
                crate::diagnostics::event("net.ice_direct");
            }
        } else if peer.direct_verified {
            peer.direct_verified = false;
            peer.pending_direct_ping = None;
            peer.rtt_ms = 0;
            crate::diagnostics::event("net.ice_relay");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(a: SocketAddr, b: SocketAddr, now: Instant) -> (Box<Link>, Box<Link>) {
        let first = Link::new(
            Paths {
                base: a,
                public: a,
                remote: Some(b),
                lan: None,
            },
            true,
            now,
        )
        .unwrap();
        let second = Link::new(
            Paths {
                base: b,
                public: b,
                remote: Some(a),
                lan: None,
            },
            false,
            now,
        )
        .unwrap();
        (first, second)
    }

    fn step(from: &mut Link, to: &mut Link, now: Instant, deliver: bool) {
        if let Some(raw) = from.offer(now)
            && deliver
        {
            to.receive_offer(Offer::parse(&raw).unwrap(), now);
        }
        let src = from.paths.base;
        from.drive(now, |dst, bytes| {
            assert_eq!(dst, to.paths.base);
            assert!(is_stun(bytes));
            if deliver {
                to.accept(now, src, StunMessage::parse(bytes).unwrap());
            }
        });
    }

    #[test]
    fn five_players_negotiate_ten_independent_pairs_and_recover() {
        let start = Instant::now();
        for i in 0..5 {
            for j in i + 1..5 {
                let left = SocketAddr::from(([10, 0, 0, i + 1], 27015));
                let right = SocketAddr::from(([10, 0, 0, j + 1], 27015));
                let (mut a, mut b) = pair(left, right, start);
                for n in 0..300 {
                    let now = start + Duration::from_millis(10 * n);
                    step(&mut a, &mut b, now, n > 2);
                    step(&mut b, &mut a, now, n > 5);
                }
                assert_eq!(a.selected, Some(right));
                assert_eq!(b.selected, Some(left));
                assert!(a.agent.as_ref().unwrap().state().is_connected());
                assert!(b.agent.as_ref().unwrap().state().is_connected());
                let drop_at = start + Duration::from_secs(3);
                a.fallback(drop_at);
                b.fallback(drop_at);
                assert!(a.selected.is_none() && b.selected.is_none());
                a.drive(drop_at + Duration::from_secs(1), |_, _| {
                    panic!("retry too early")
                });
                for n in 0..150 {
                    let now = drop_at + RETRY + Duration::from_millis(10 * n);
                    step(&mut a, &mut b, now, true);
                    step(&mut b, &mut a, now, true);
                }
                assert_eq!(a.selected, Some(right));
                assert_eq!(b.selected, Some(left));
            }
        }
    }

    #[test]
    fn two_nat_mappings_nominate_the_reflected_ports_without_per_frame_probes() {
        let start = Instant::now();
        let left = "192.0.2.1:38001".parse().unwrap();
        let right = "198.51.100.2:40005".parse().unwrap();
        let mut a = Link::new(
            Paths {
                base: "10.1.1.1:15678".parse().unwrap(),
                public: left,
                remote: Some(right),
                lan: None,
            },
            true,
            start,
        )
        .unwrap();
        let mut b = Link::new(
            Paths {
                base: "192.168.1.5:21005".parse().unwrap(),
                public: right,
                remote: Some(left),
                lan: None,
            },
            false,
            start,
        )
        .unwrap();
        let mut checks = 0;
        let mut signals = 0;
        for frame in 0..1800 {
            let now = start + Duration::from_millis(frame * 1000 / 60);
            {
                let (sender, receiver) = (&mut a, &mut b);
                if let Some(raw) = sender.offer(now) {
                    signals += 1;
                    receiver.receive_offer(Offer::parse(&raw).unwrap(), now);
                }
                if let Some(raw) = receiver.offer(now) {
                    signals += 1;
                    sender.receive_offer(Offer::parse(&raw).unwrap(), now);
                }
            }
            a.drive(now, |dst, bytes| {
                assert_eq!(dst, right);
                checks += 1;
                b.accept(now, left, StunMessage::parse(bytes).unwrap());
            });
            b.drive(now, |dst, bytes| {
                assert_eq!(dst, left);
                checks += 1;
                a.accept(now, right, StunMessage::parse(bytes).unwrap());
            });
            if frame >= 120 {
                assert_eq!(a.selected, Some(right));
                assert_eq!(b.selected, Some(left));
            }
        }
        eprintln!("30s at 60 ticks/s, one pair: {checks} STUN datagrams, {signals} signals");
        assert!(checks < 100 && signals <= 10);
    }

    #[test]
    fn malformed_signalling_and_unanswered_checks_never_nominate() {
        assert!(Offer::parse(&[0; OFFER]).is_none());
        let start = Instant::now();
        let (mut a, mut b) = pair(
            "127.0.0.1:6100".parse().unwrap(),
            "127.0.0.1:6200".parse().unwrap(),
            start,
        );
        let mut offer = b.offer(start).unwrap();
        assert!(Offer::parse(&offer[..OFFER - 1]).is_none());
        a.receive_offer(Offer::parse(&offer).unwrap(), start);
        offer[6] ^= 1;
        a.receive_offer(Offer::parse(&offer).unwrap(), start);
        assert!(a.remote == Some(b.local));
        let mut packets = 0;
        for i in 0..1000 {
            a.drive(start + Duration::from_millis(i * 10), |_, _| packets += 1);
        }
        assert!((1..=16).contains(&packets));
        assert!(a.selected.is_none());
    }

    #[test]
    fn short_code_uses_real_relay_then_ice_then_relay_on_silence() {
        let _guard = crate::TEST_INPUT_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let _ = leave_lobby();
        let server = RelayServerHandle::spawn(spofy_relay::RelayConfig {
            bind_addr: "127.0.0.1:0".into(),
            ..Default::default()
        })
        .unwrap();
        let relay = server.local_addr();
        let host = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = host.local_addr().unwrap();
        host.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let id = 8001;
        host.send_to(
            &RelayMessage::CreateRoom {
                peer_id: id,
                host_name: "Host".into(),
                platform: PlatformTag::PcWindows,
                local_lan_port: addr.port(),
            }
            .encode(),
            relay,
        )
        .unwrap();
        let mut buf = [0; 1500];
        let (size, _) = host.recv_from(&mut buf).unwrap();
        let Some(RelayMessage::RoomCreated { room_code, .. }) = RelayMessage::decode(&buf[..size])
        else {
            panic!("create")
        };
        join_room_by_code(&relay.to_string(), &room_code.format_string(), "Guest").unwrap();
        let (guest_id, guest) = {
            let rt = COOP_RUNTIME.lock().unwrap();
            (rt.local_peer_id, rt.ice_base.unwrap())
        };
        let mut other = Link::new(
            Paths {
                base: addr,
                public: addr,
                remote: Some(guest),
                lan: None,
            },
            id > guest_id,
            Instant::now(),
        )
        .unwrap();
        let forward = |payload: Vec<u8>| {
            host.send_to(
                &RelayMessage::RelayForward {
                    room_code,
                    sender_peer_id: id,
                    target_peer_id: guest_id,
                    payload,
                }
                .encode(),
                relay,
            )
            .unwrap();
        };
        forward(
            CoopPacket {
                kind: PKT_STATE,
                peer_id: id,
                flags: FLAG_IS_HOST,
                room_code,
                seq: 1,
                name: "Host".into(),
                pos: [20., 30., 5.],
                ..Default::default()
            }
            .encode()
            .to_vec(),
        );
        host.set_nonblocking(true).unwrap();
        let frame = LocalCoopFrame {
            pos: [22., 31., 5.],
            ..Default::default()
        };
        let deadline = Instant::now() + Duration::from_secs(4);
        let mut direct = false;
        while Instant::now() < deadline {
            let _ = tick_network_and_peers(&frame);
            let now = Instant::now();
            while let Ok((n, src)) = host.recv_from(&mut buf) {
                if src == relay {
                    if let Some(RelayMessage::RelayForward {
                        sender_peer_id,
                        target_peer_id,
                        payload,
                        ..
                    }) = RelayMessage::decode(&buf[..n])
                        && let Some(data) = Offer::parse(&payload)
                    {
                        assert_eq!((sender_peer_id, target_peer_id), (guest_id, id));
                        other.receive_offer(data, now);
                    }
                } else if src == guest && is_stun(&buf[..n]) {
                    other.accept(now, src, StunMessage::parse(&buf[..n]).unwrap());
                }
            }
            if let Some(bytes) = other.offer(now) {
                forward(bytes.to_vec())
            }
            other.drive(now, |dst, raw| {
                host.send_to(raw, dst).unwrap();
            });
            if other.selected == Some(guest)
                && COOP_RUNTIME
                    .lock()
                    .unwrap()
                    .peers
                    .iter()
                    .any(|p| p.direct_verified && p.addr == addr && negotiated(p))
            {
                direct = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(direct, "no ICE nomination on loopback");
        assert!(send_raw_to_all_locked(
            &COOP_RUNTIME.lock().unwrap(),
            b"direct-check"
        ));
        host.set_nonblocking(false).unwrap();
        let mut got_direct = false;
        for _ in 0..64 {
            let (n, src) = host.recv_from(&mut buf).unwrap();
            if src == guest && &buf[..n] == b"direct-check" {
                got_direct = true;
                break;
            }
        }
        assert!(
            got_direct,
            "payload must bypass the relay on the nominated pair"
        );
        host.set_nonblocking(true).unwrap();
        {
            let mut rt = COOP_RUNTIME.lock().unwrap();
            rt.peers[0].last_direct_rx = Some(Instant::now() - Duration::from_secs(4));
        }
        let _ = tick_network_and_peers(&frame);
        {
            let rt = COOP_RUNTIME.lock().unwrap();
            assert_eq!(rt.peers.len(), 1);
            assert!(!rt.peers[0].direct_verified);
            assert_eq!(rt.room_code, room_code);
            assert_eq!(rt.relay_addr, Some(relay));
            assert!(send_raw_to_all_locked(&rt, b"fallback-check"));
        }
        let until = Instant::now() + Duration::from_secs(1);
        let mut returned = false;
        while Instant::now() < until {
            if let Ok((n, src)) = host.recv_from(&mut buf)
                && src == relay
                && let Some(RelayMessage::RelayForward { payload, .. }) =
                    RelayMessage::decode(&buf[..n])
                && payload == b"fallback-check"
            {
                returned = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(3));
        }
        let _ = leave_lobby();
        assert!(returned);
    }
}
