//! Bounded MYRL route measurements on the connection worker, never on a frame tick.
use super::*;

const ROUNDS: usize = 3;

struct Path {
    addr: SocketAddr,
    pending: Vec<(u32, u64)>,
    replies: Vec<u32>,
    load: u8,
    rooms: u16,
    observed: Option<WireAddr>,
    alternate: Option<SocketAddr>,
}

impl Path {
    fn new(addr: SocketAddr) -> Self {
        Self {
            addr,
            pending: Vec::new(),
            replies: Vec::new(),
            load: 0,
            rooms: 0,
            observed: None,
            alternate: None,
        }
    }

    fn send(&mut self, v4: Option<&UdpSocket>, v6: Option<&UdpSocket>, primary: bool) {
        let nonce = generate_peer_id();
        let client_ms = coop_now_ms();
        let packet = RelayMessage::StunProbe {
            nonce,
            client_ms,
            probe_flags: if primary { STUN_FLAG_WANT_ALT_PORT } else { 0 },
        }
        .encode();
        if send_on_matched_pair(v4, v6, &packet, self.addr) {
            self.pending.push((nonce, client_ms));
        }
    }

    fn record(&mut self, nonce: u32, stamp: u64, now: u64) -> bool {
        let Some(i) = self.pending.iter().position(|&id| id == (nonce, stamp)) else {
            return false;
        };
        self.pending.swap_remove(i);
        self.replies
            .push(now.saturating_sub(stamp).min(9999) as u32);
        true
    }

    fn median(&self) -> Option<u32> {
        self.replies.get(self.replies.len() / 2).copied()
    }

    fn score(&self) -> u32 {
        // A single fast reply is weak evidence compared to a stable path.
        self.median().map_or(u32::MAX, |rtt| {
            rtt + u32::from(self.load) / 2 + 60 * (ROUNDS - self.replies.len()) as u32
        })
    }
}

pub(super) fn measure(
    generation: u64,
    targets: Vec<(RelayRegion, String)>,
) -> (Vec<RegionProbeInfo>, Option<u8>) {
    let mut paths = Vec::<Path>::new();
    let mut groups = Vec::new();
    for (region, endpoint) in targets {
        let mut ids = Vec::new();
        if !endpoint.is_empty()
            && !is_unhosted_default_relay_host(&endpoint)
            && let Ok((_, addrs)) =
                resolve_socket_addrs_ordered(&endpoint, DEFAULT_CONFIG_RELAY_PORT)
        {
            for addr in addrs {
                let idx = paths
                    .iter()
                    .position(|p| p.addr == addr)
                    .unwrap_or_else(|| {
                        paths.push(Path::new(addr));
                        paths.len() - 1
                    });
                ids.push(idx);
            }
        }
        groups.push((region, endpoint, ids));
    }
    let primary_count = paths.len();
    let addrs: Vec<_> = paths.iter().map(|p| p.addr).collect();
    let (v4, v6) = bind_matched_udp_pair(&addrs).unwrap_or_default();
    let start = Instant::now();
    let mut rounds = 0;
    let mut buf = [0; MAX_UDP_PAYLOAD + 64];
    while primary_count > 0
        && start.elapsed() < Duration::from_millis(400)
        && COOP_REGION_PROBE_GEN.load(Ordering::Acquire) == generation
    {
        if rounds < ROUNDS && start.elapsed() >= Duration::from_millis(60 * rounds as u64) {
            for p in &mut paths[..primary_count] {
                p.send(v4.as_ref(), v6.as_ref(), true);
            }
            rounds += 1;
        }
        let Some((n, src, _)) = recv_on_matched_pair(v4.as_ref(), v6.as_ref(), &mut buf) else {
            if rounds == ROUNDS
                && paths[..primary_count]
                    .iter()
                    .all(|p| p.replies.len() == ROUNDS)
                && paths[primary_count..].iter().all(|p| p.observed.is_some())
            {
                break;
            }
            std::thread::sleep(Duration::from_millis(3));
            continue;
        };
        let Some(RelayMessage::StunReflect {
            nonce,
            client_ms,
            load_pct,
            active_rooms,
            alt_stun_port,
            observed_addr,
            ..
        }) = RelayMessage::decode(&buf[..n])
        else {
            continue;
        };
        let Some(idx) = paths.iter().position(|p| p.addr == src) else {
            continue;
        };
        let p = &mut paths[idx];
        if !observed_addr
            .to_socket_addr()
            .is_some_and(|a| a.is_ipv4() == src.is_ipv4() && a.port() != 0)
            || !p.record(nonce, client_ms, coop_now_ms())
        {
            continue;
        }
        p.observed = Some(observed_addr);
        p.load = load_pct;
        p.rooms = active_rooms;
        // Never follow a second redirect from the auxiliary NAT socket.
        if idx < primary_count && p.alternate.is_none() {
            let port = if alt_stun_port != 0 {
                alt_stun_port
            } else {
                groups
                    .iter()
                    .find(|(region, ep, ids)| ids.contains(&idx) && ep == region.default_endpoint())
                    .map_or(0, |(region, _, _)| region.default_alt_stun_port())
            };
            if port != 0 && port != src.port() {
                let addr = SocketAddr::new(src.ip(), port);
                p.alternate = Some(addr);
                if !paths.iter().any(|other| other.addr == addr) {
                    let mut alt = Path::new(addr);
                    alt.send(v4.as_ref(), v6.as_ref(), false);
                    paths.push(alt);
                }
            }
        }
    }
    for p in &mut paths {
        p.replies.sort_unstable();
    }
    // Never compare an IPv6 reflection with an IPv4 one or two different source sockets.
    let nat = [v4.as_ref(), v6.as_ref()]
        .into_iter()
        .flatten()
        .find_map(|socket| {
            let local = socket.local_addr().ok()?;
            let mut reflected = paths
                .iter()
                .filter(|p| p.addr.is_ipv4() == local.is_ipv4())
                .filter_map(|p| p.observed);
            Some(classify_nat(
                reflected.next()?,
                reflected.next()?,
                local.port(),
            ))
        });
    let results = groups
        .into_iter()
        .map(|(region, endpoint, ids)| {
            let best = ids
                .into_iter()
                .map(|i| &paths[i])
                .filter(|p| p.observed.is_some())
                .min_by_key(|p| p.score());
            RegionProbeInfo {
                region,
                endpoint,
                rtt_ms: best.and_then(Path::median),
                load_pct: best.map_or(0, |p| p.load),
                active_rooms: best.map_or(0, |p| p.rooms),
                reachable: best.is_some(),
                preferred: best.map(|p| p.addr),
                score: best.map_or(u32::MAX, Path::score),
            }
        })
        .collect();
    (results, nat)
}

#[cfg(test)]
mod tests {
    use super::*;
    use spofy_relay::RelayConfig;

    #[test]
    fn prefer_consistent_replies_and_discard_duplicates() {
        let mut path = Path::new("127.0.0.1:1234".parse().unwrap());
        path.pending.push((1, 10));
        assert!(!path.record(2, 10, 20));
        assert!(!path.record(1, 11, 20));
        assert!(path.record(1, 10, 20));
        assert!(!path.record(1, 10, 21));
        let mut stable = Path::new("[::1]:1234".parse().unwrap());
        stable.replies = vec![35, 38, 43];
        assert!(stable.score() < path.score());
        assert_eq!(stable.median(), Some(38));
    }

    fn server() -> RelayServerHandle {
        RelayServerHandle::spawn(RelayConfig {
            bind_addr: "127.0.0.1:0".into(),
            ..Default::default()
        })
        .unwrap()
    }

    #[test]
    fn silent_ipv6_and_first_ipv4_do_not_hide_a_working_relay() {
        let _guard = crate::TEST_INPUT_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let relay = server();
        let silent = UdpSocket::bind("127.0.0.1:0").unwrap();
        let key = "alternate.test:27019";
        let mut addrs = vec![silent.local_addr().unwrap(), relay.local_addr()];
        let silent_v6 = UdpSocket::bind("[::1]:0").ok();
        if let Some(s) = silent_v6.as_ref() {
            addrs.push(s.local_addr().unwrap());
        }
        *RELAY_DNS_CACHE.lock().unwrap() = Some((key.into(), addrs, Instant::now()));
        let (found, nat) = measure(
            COOP_REGION_PROBE_GEN.load(Ordering::Acquire),
            vec![(RelayRegion::EuCentral, key.into())],
        );
        assert_eq!(found[0].preferred, Some(relay.local_addr()));
        assert!(nat.is_none());
        let mut registry = COOP_REGION_REGISTRY.lock().unwrap();
        let previous = std::mem::replace(&mut registry.probes, found);
        let last = std::mem::replace(&mut registry.last_probe_ms, coop_now_ms());
        drop(registry);
        let (_, ordered) = resolve_relay_socket_addrs(key).unwrap();
        let mut registry = COOP_REGION_REGISTRY.lock().unwrap();
        registry.probes = previous;
        registry.last_probe_ms = last;
        drop(registry);
        *RELAY_DNS_CACHE.lock().unwrap() = None;
        assert_eq!(ordered[0], relay.local_addr());
    }

    #[test]
    fn missing_room_on_first_address_does_not_cancel_join_on_second() {
        let _guard = crate::TEST_INPUT_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let _ = leave_lobby();
        let empty = server();
        let right = server();
        let host = UdpSocket::bind("127.0.0.1:0").unwrap();
        host.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        host.send_to(
            &RelayMessage::CreateRoom {
                peer_id: 7001,
                host_name: "Host".into(),
                platform: PlatformTag::PcWindows,
                local_lan_port: 27015,
            }
            .encode(),
            right.local_addr(),
        )
        .unwrap();
        let mut buf = [0; MAX_UDP_PAYLOAD];
        let (n, _) = host.recv_from(&mut buf).unwrap();
        let Some(RelayMessage::RoomCreated { room_code, .. }) = RelayMessage::decode(&buf[..n])
        else {
            panic!("expected room")
        };
        let key = "multi.test:27019";
        *RELAY_DNS_CACHE.lock().unwrap() = Some((
            key.into(),
            vec![empty.local_addr(), right.local_addr()],
            Instant::now(),
        ));
        let joined = join_room_by_code(key, &room_code.format_string(), "Guest");
        let winner = COOP_RUNTIME.lock().unwrap().relay_addr;
        let _ = leave_lobby();
        clear_recent_custom_relays();
        *RELAY_DNS_CACHE.lock().unwrap() = None;
        assert_eq!(joined.unwrap(), room_code.format_string());
        assert_eq!(winner, Some(right.local_addr()));
    }
}
