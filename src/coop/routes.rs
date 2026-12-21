//! Bidirectional checks over existing MYRL Ping/Pong. These test reachability,
//! not identity. Signalling still comes from the room relay.
use std::net::SocketAddr;

pub(super) fn matches_sender(packet: &super::MycpPacket, sender: u32) -> bool {
    use super::MycpPacket::*;
    if sender == 0 {
        return false;
    }
    match packet {
        State(p) => p.peer_id == sender,
        Event(p) => p.peer_id == sender,
        WorldSync(p) => p.host_peer_id == sender,
        StateBag(p) => p.peer_id == sender,
        StorySync(p) => p.peer_id == sender,
        PartySync(p) => p.peer_id == sender,
        Chat(p) => p.sender_peer_id == sender,
        KillNotice(p) => p.victim_peer_id == sender || p.killer_peer_id == sender,
    }
}

#[derive(Clone, Debug)]
struct Probe {
    addr: SocketAddr,
    nonce: u32,
    sent: u64,
}

#[derive(Default, Clone, Debug)]
pub(super) struct Checks(Vec<Probe>);

impl Checks {
    pub(super) fn begin(&mut self, addr: SocketAddr, now: u64) -> Option<u32> {
        self.0.retain(|p| now.saturating_sub(p.sent) < 1000);
        if self.0.len() >= 3 || self.0.iter().any(|p| p.addr == addr) {
            return None;
        }
        let nonce = super::generate_peer_id();
        self.0.push(Probe {
            addr,
            nonce,
            sent: now,
        });
        Some(nonce)
    }

    pub(super) fn confirm(
        &mut self,
        addr: SocketAddr,
        nonce: u32,
        stamp: u64,
        arrival: u64,
    ) -> Option<u16> {
        let i = self
            .0
            .iter()
            .position(|p| p.addr == addr && p.nonce == nonce && p.sent == stamp)?;
        self.0.swap_remove(i);
        arrival
            .checked_sub(stamp)
            .filter(|ms| *ms < 1000)
            .map(|ms| ms.max(1) as u16)
    }
}

pub(super) fn prefer(current: Option<u16>, candidate: u16) -> bool {
    current.is_none_or(|rtt| rtt > 0 && candidate.saturating_add(10) < rtt)
}

pub(super) fn timeout_ms(rtt: u16, jitter: f32, interval: f32) -> u64 {
    // At least four far-tier frames, with extra headroom for high variance.
    let margin = u64::from(rtt) * 3 + (jitter * 5.0 + interval * 4.0) as u64;
    margin.clamp(1000, 2500)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn loopback_room_checks_path_then_falls_back_and_targets_only_due_peers() {
        use super::super::*;
        let _guard = crate::TEST_INPUT_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let (_, port) = host_lobby_ephemeral("RouteHost").unwrap();
        let host = SocketAddr::from(([127, 0, 0, 1], port));
        let relay = UdpSocket::bind("127.0.0.1:0").unwrap();
        let direct = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = direct.local_addr().unwrap();
        let code = RoomCode::parse("ABCDEF").unwrap();
        {
            let mut rt = COOP_RUNTIME.lock().unwrap();
            rt.relay_addr = Some(relay.local_addr().unwrap());
            rt.room_code = code;
            upsert_pending_punch_locked(&mut rt, 11, Some(addr), None, NAT_UNKNOWN);
        }
        let state = CoopPacket {
            kind: PKT_STATE,
            peer_id: 11,
            room_code: code,
            seq: 1,
            pos: [10., 20., 30.],
            ..Default::default()
        };
        for id in [11, 12, 13] {
            let st = CoopPacket {
                peer_id: id,
                ..state.clone()
            };
            let fwd = RelayMessage::RelayForward {
                room_code: code,
                sender_peer_id: id,
                target_peer_id: 0,
                payload: st.encode().to_vec(),
            }
            .encode();
            relay.send_to(&fwd, host).unwrap();
        }
        let frame = LocalCoopFrame {
            pos: [15., 15., 20.],
            ..Default::default()
        };
        for _ in 0..10 {
            std::thread::sleep(Duration::from_millis(5));
            if tick_network_and_peers(&frame).peers.len() == 3 {
                break;
            }
        }
        direct.send_to(&state.encode(), host).unwrap();
        std::thread::sleep(Duration::from_millis(5));
        tick_network_and_peers(&frame);
        assert!(!COOP_RUNTIME.lock().unwrap().peers[0].direct_verified);
        let mut buf = [0; 1500];
        direct
            .set_read_timeout(Some(Duration::from_millis(300)))
            .unwrap();
        let (nonce, client_ms) = loop {
            let n = direct.recv(&mut buf).expect("direct path probe");
            if let Some(RelayMessage::Ping { nonce, client_ms }) = RelayMessage::decode(&buf[..n]) {
                break (nonce, client_ms);
            }
        };
        direct
            .send_to(&RelayMessage::Pong { nonce, client_ms }.encode(), host)
            .unwrap();
        std::thread::sleep(Duration::from_millis(5));
        tick_network_and_peers(&frame);
        {
            let mut rt = COOP_RUNTIME.lock().unwrap();
            assert!(rt.peers[0].direct_verified);
            assert_eq!(rt.peers[0].addr, addr);
            send_relay_subset(&rt, b"subset", &[12, 13]);
            rt.peers[0].last_direct_rx = Some(Instant::now() - Duration::from_secs(3));
        }
        relay
            .set_read_timeout(Some(Duration::from_millis(300)))
            .unwrap();
        let mut targets = Vec::new();
        while targets.len() < 2 {
            let n = relay.recv(&mut buf).unwrap();
            if let Some(RelayMessage::RelayForward {
                target_peer_id,
                payload,
                ..
            }) = RelayMessage::decode(&buf[..n])
                && payload == b"subset"
            {
                targets.push(target_peer_id);
            }
        }
        assert_eq!(targets, [12, 13]);
        tick_network_and_peers(&frame);
        assert!(!COOP_RUNTIME.lock().unwrap().peers[0].direct_verified);
        let _ = leave_lobby();
        stop_lan_discovery();
    }

    #[test]
    fn lost_peer_intro_recovers_roster_without_handing_out_a_new_slot() {
        use super::super::*;
        let _guard = crate::TEST_INPUT_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let (_, port) = host_lobby_ephemeral("Host").unwrap();
        let host = SocketAddr::from(([127, 0, 0, 1], port));
        let relay = UdpSocket::bind("127.0.0.1:0").unwrap();
        let guest = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = guest.local_addr().unwrap();
        let code = RoomCode::parse("ABCDEF").unwrap();
        let id = {
            let mut rt = COOP_RUNTIME.lock().unwrap();
            rt.relay_addr = Some(relay.local_addr().unwrap());
            rt.room_code = code;
            rt.room_pass_hash64 = 123;
            rt.roster_checked = Some(Instant::now() - Duration::from_secs(6));
            rt.local_peer_id
        };
        let frame = LocalCoopFrame {
            pos: [15., 15., 20.],
            ..Default::default()
        };
        assert!(tick_network_and_peers(&frame).peers.is_empty());
        relay
            .set_read_timeout(Some(Duration::from_secs(1)))
            .unwrap();
        let mut buf = [0; 1500];
        let registered = (0..32).any(|_| {
            let n = relay.recv(&mut buf).expect("roster refresh");
            matches!(RelayMessage::decode(&buf[..n]),
                Some(RelayMessage::JoinRoomWithSecret { room_code, peer_id, pass_hash64: 123, .. })
                if room_code == code && peer_id == id)
        });
        assert!(registered);
        let guest_id = id.wrapping_add(1).max(1);
        relay
            .send_to(
                &RelayMessage::RoomJoined {
                    room_code: code,
                    assigned_slot: 0,
                    host_peer_id: id,
                    public_addr: WireAddr::from_socket_addr(host),
                    peers: vec![PeerEndpoint {
                        peer_id: guest_id,
                        platform: PlatformTag::PcWindows,
                        slot: 1,
                        local_lan_port: addr.port(),
                        public_addr: WireAddr::from_socket_addr(addr),
                        name: "Guest".into(),
                    }],
                }
                .encode(),
                host,
            )
            .unwrap();
        COOP_RUNTIME
            .lock()
            .unwrap()
            .transport
            .as_ref()
            .unwrap()
            .wait_for_input(1);
        assert!(tick_network_and_peers(&frame).peers.is_empty());
        {
            let rt = COOP_RUNTIME.lock().unwrap();
            assert!(
                rt.pending_punch_targets
                    .iter()
                    .any(|m| m.peer_id == guest_id && m.public_addr == addr)
            );
        }
        let _ = leave_lobby();
    }

    #[test]
    fn only_a_fresh_matching_reply_can_nominate_a_path() {
        let mut checks = Checks::default();
        let a = "127.0.0.1:8000".parse().unwrap();
        let b = "127.0.0.1:8001".parse().unwrap();
        let n = checks.begin(a, 100).unwrap();
        assert_eq!(checks.begin(a, 101), None);
        assert_eq!(checks.confirm(b, n, 100, 124), None);
        assert_eq!(checks.confirm(a, n ^ 1, 100, 124), None);
        assert_eq!(checks.confirm(a, n, 99, 124), None);
        assert_eq!(checks.confirm(a, n, 100, 124), Some(24));
        assert_eq!(checks.confirm(a, n, 100, 125), None);
        let late = checks.begin(b, 130).unwrap();
        assert_eq!(checks.confirm(b, late, 130, 1130), None);
    }

    #[test]
    fn prefer_stable_routes_and_bound_failover() {
        assert!(prefer(None, 120));
        assert!(!prefer(Some(42), 40));
        assert!(prefer(Some(42), 10));
        assert_eq!(timeout_ms(120, 4., 25.), 1000);
        assert_eq!(timeout_ms(500, 200., 250.), 2500);
    }
}
