//! Retry room delivery independently of the direct path. Only the game
//! thread can publish a fresh pose, including after a long streaming pause.
use super::*;

#[derive(Default)]
pub(super) struct Watch {
    pub(super) warned: bool,
    quiet: Option<Instant>,
    retry: Option<Instant>,
    retries: u8,
}

impl Watch {
    pub(super) const EMPTY: Self = Self {
        warned: false,
        quiet: None,
        retry: None,
        retries: 0,
    };
    fn due(&mut self, now: Instant, missing: bool) -> bool {
        if !missing {
            if self.retries > 0 {
                crate::diagnostics::event("net.exchange_restored");
            }
            self.quiet = None;
            self.retries = 0;
            self.retry = None;
            return false;
        }
        let since = self.retry.unwrap_or(*self.quiet.get_or_insert(now));
        let delay = [850, 1500, 3000, 5000][usize::from(self.retries.min(3))];
        if now.saturating_duration_since(since) < Duration::from_millis(delay) {
            return false;
        }
        self.retry = Some(now);
        self.retries = self.retries.saturating_add(1);
        true
    }
}

pub(super) fn tick(rt: &mut CoopRuntime, now: Instant, ms: u64, resumed: bool) {
    if rt.is_dedicated_server {
        return;
    }
    let missing = if rt.mode == COOP_MODE_CLIENT {
        !rt.peers
            .iter()
            .any(|p| p.peer_id == rt.host_peer_id && p.has_valid_pose && p.arrival.fresh(ms))
    } else {
        rt.peers.iter().any(|p| !p.arrival.fresh(ms))
            || rt
                .pending_punch_targets
                .iter()
                .any(|m| !rt.peers.iter().any(|p| p.peer_id == m.peer_id))
    };
    let retry = rt.recovery.due(now, missing);
    if !resumed && !retry {
        return;
    }
    if resumed {
        crate::diagnostics::event("net.engine_resumed");
        rt.last_tx_discrete_sig = 0;
    }
    rt.last_tx = None;
    rt.last_keyframe = None;
    let relay = rt.relay_addr.filter(|_| !rt.room_code.is_zero());
    for peer in &mut rt.peers {
        if peer.arrival.fresh(ms) {
            continue;
        }
        // Never extrapolate a pre-freeze turn or reuse an outstanding admission.
        peer.veh_jitter.clear();
        peer.ped_jitter.clear();
        peer.clock_mapper.reset();
        peer.route_checks = routes::Checks::default();
        peer.punch_burst_count = 0;
        if relay.is_some() && peer.direct_verified {
            if let Some(link) = peer.ice.as_mut() {
                link.fallback(now);
            }
            peer.direct_verified = false;
            peer.pending_direct_ping = None;
            peer.rtt_ms = 0;
        }
    }
    if !missing {
        return;
    }
    if rt.recovery.retries == 1 {
        crate::diagnostics::event("net.retry_game_data");
    }
    for m in &mut rt.pending_punch_targets {
        if m.burst_count >= 12 {
            m.burst_count = 0;
        }
    }
    let hello = CoopPacket {
        kind: PKT_HELLO,
        peer_id: rt.local_peer_id,
        room_code: rt.room_code,
        name: rt.player_name.clone(),
        platform: PlatformTag::PcWindows,
        tx_stamp_ms: ms as u32,
        ..Default::default()
    }
    .encode();
    if let Some(addr) = relay {
        if rt.relay_rejoin_attempts == 0
            && rt
                .roster_checked
                .is_none_or(|t| now.saturating_duration_since(t) >= Duration::from_millis(1500))
        {
            rt.roster_checked = Some(now);
            let _ = send_udp_locked(rt, &room_registration(rt), addr);
        }
        // Force one relay copy even when the stale route was marked direct.
        let _ = send_relay_subset(rt, &hello, &[0]);
    } else {
        send_raw_to_all_locked(rt, &hello);
    }
}

#[test]
fn retry_is_bounded_and_resets_after_a_fresh_frame() {
    let now = Instant::now();
    let mut watch = Watch::default();
    let mut due = |ms, quiet| watch.due(now + Duration::from_millis(ms), quiet);
    assert!(!due(0, true));
    assert!(due(850, true));
    assert!(!due(851, true));
    assert!(due(2350, true));
    assert!(!due(2400, false));
    assert!(!due(2500, true));
    assert!(due(3350, true));
}
