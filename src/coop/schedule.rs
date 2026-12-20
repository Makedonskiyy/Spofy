//! Independent send clocks. A slow or distant peer must not pace the whole room.
use super::distance_tiered_tx_interval_ms;

/// World snapshots have their own clock, independent of player motion.
pub(super) fn world_interval_ms(rtt: Option<u32>) -> u64 {
    match rtt.unwrap_or(0) {
        150.. => 150,
        80.. => 125,
        _ => 95,
    }
}

pub(super) fn world_scan_interval_ms(rtt: Option<u32>) -> u64 {
    // Preserve the host's 10 Hz scan ceiling on fast connections.
    world_interval_ms(rtt).max(100)
}

/// A shared world delta may slow down only when *every* observer is far away.
pub(super) fn world_cadence(
    e: &super::WorldSyncEntity,
    observers: &[[f32; 3]],
    candidates: &[super::WorldSyncPedCandidate],
    rtt: Option<u32>,
) -> menyoo_mp_proto::WorldSyncCadence {
    use menyoo_mp_proto::WorldSyncCadence::{Distant, Normal, Parked};
    if e.flags & !super::WORLD_ENT_FLAG_HAS_DRIVER != 0 || e.is_mission() {
        return Normal;
    }
    let speed2 = e.vel.iter().map(|v| v * v).sum::<f32>();
    if e.is_veh && !e.has_driver() && speed2 < 0.01 {
        return Parked;
    }
    if rtt.is_some_and(|ms| ms >= 150)
        || !(0.01..=16.0).contains(&speed2)
        || observers.is_empty()
        || !observers.iter().all(|p| {
            let dx = p[0] - e.pos[0];
            let dy = p[1] - e.pos[1];
            dx * dx + dy * dy > 75.0 * 75.0
        })
    {
        return Normal;
    }
    if !e.is_veh
        && candidates.iter().any(|c| {
            c.entity.net_id == e.net_id && (c.flags != 0 || c.weapon_hash != 0 || c.health_pct == 0)
        })
    {
        return Normal;
    }
    Distant
}

pub(super) fn interval(distance: f32, direct_rtt: Option<u32>, jitter: f32, peers: usize) -> u64 {
    let fast = distance < 50.0 && direct_rtt.is_some_and(|rtt| rtt < 25) && peers <= 4;
    let tier = if fast {
        16
    } else {
        distance_tiered_tx_interval_ms(distance)
    };
    // Only react to variation, not fixed WAN latency. Bound backoff for nearby drivers.
    let floor = match peers {
        0..=4 => 16,
        5..=8 => 33,
        _ => 40,
    };
    let penalty = ((jitter - 8.0).max(0.0) * 0.5).round() as u64;
    tier.max(floor + penalty.min(16))
}

pub(super) fn due(prev: u64, now: u64, interval: u64) -> Option<u64> {
    let elapsed = now.saturating_sub(prev);
    if prev == 0 || interval == 0 || elapsed >= interval * 2 {
        Some(now) // never replay missed ticks after a stall
    } else if elapsed >= interval {
        Some(prev + interval) // keep the fractional frame for the next deadline
    } else {
        None
    }
}

pub(super) fn relevant(d2: f32, radius: f32, inside: bool) -> bool {
    let exit = if inside { radius + 15.0 } else { radius };
    d2 <= exit * exit
}

pub(super) fn rotate_window(cursor: &mut usize, len: usize, budget: usize) -> usize {
    if len <= budget {
        *cursor = 0;
        return 0;
    }
    let start = *cursor % len;
    *cursor = (start + budget) % len;
    start
}

#[cfg(test)]
mod world_tests;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn world_scans_wait_for_the_send_window() {
        for (rtt, interval) in [
            (None, 95),
            (Some(79), 95),
            (Some(80), 125),
            (Some(120), 125),
            (Some(149), 125),
            (Some(150), 150),
        ] {
            assert_eq!(world_interval_ms(rtt), interval);
            for fps in [30, 60, 120, 144] {
                let mut last = 0;
                let mut scans = 0;
                for frame in 1..=fps {
                    let now = frame * 1000 / fps;
                    if now - last >= world_scan_interval_ms(rtt) {
                        assert!(now - last >= interval);
                        last = now;
                        scans += 1;
                    }
                }
                assert!((6..=10).contains(&scans));
            }
        }
    }

    #[test]
    fn saturated_windows_reach_every_entity() {
        for (len, cap) in [(31usize, 16), (19, 8)] {
            let mut cursor = 0;
            let mut seen = vec![false; len];
            for _ in 0..len.div_ceil(cap) {
                let start = rotate_window(&mut cursor, len, cap);
                for i in 0..cap {
                    seen[(start + i) % len] = true;
                }
            }
            assert!(seen.into_iter().all(|v| v));
            assert_eq!(rotate_window(&mut cursor, 0, cap), 0);
        }
    }

    #[test]
    fn vehicle_at_120ms_rtt_does_not_reverse_or_jump_after_a_dropped_snapshot() {
        use super::super::{
            AdaptiveJitterEstimator, PoseSnapshot, SenderClockMapper, SnapshotJitterBuffer,
            motion_delay_ms,
        };
        let mut clock = SenderClockMapper::new();
        let mut jitter = AdaptiveJitterEstimator::new();
        jitter.set_tx_interval_ms(25.0);
        jitter.record_rtt(120.0);
        let mut poses = SnapshotJitterBuffer::<24>::new();
        let mut last = None;
        let mut tx = 1000u32;
        // A 30 m/s vehicle, 40 Hz sender, 60 Hz renderer. One-way latency is 60 ms
        // plus deterministic variation. Lose one update during steady movement.
        for frame in 0..180 {
            let now = 1000 + frame * 1000 / 60;
            while tx + 60 + [0, 6, 2, 9][(tx / 25 % 4) as usize] <= now {
                if tx != 2500 {
                    let arrival = tx + 60 + [0, 6, 2, 9][(tx / 25 % 4) as usize];
                    let (stamp_ms, delta) = clock.map_timestamp_with_delta(tx, arrival);
                    jitter.record_arrival_delta(delta);
                    poses.push(PoseSnapshot {
                        stamp_ms,
                        pos: [tx as f32 * 0.03, 0., 0.],
                        vel: [30., 0., 0.],
                        yaw_deg: 0.,
                        pitch_deg: 0.,
                        roll_deg: 0.,
                        yaw_rate_deg_s: 0.,
                    });
                }
                tx += 25;
            }
            let delay = motion_delay_ms(
                false,
                poses.len(),
                25.,
                jitter.jitter_ms(),
                jitter.interp_delay_u32(),
                150,
            );
            if let Some(pose) = poses.sample_monotonic(now, delay)
                && frame >= 40
            {
                let x = pose.pos[0];
                if let Some(prev) = last {
                    let step = x - prev;
                    assert!((0.2..0.8).contains(&step), "frame {frame}: {step} m");
                }
                last = Some(x);
            }
        }
        assert!(last.is_some_and(|x| x > 110.));
    }

    #[test]
    fn stable_wan_at_120ms_keeps_nearby_rate() {
        for rtt in [119, 120, 121, 200] {
            assert_eq!(interval(10., Some(rtt), 2., 3), 25);
        }
        assert_eq!(interval(10., Some(12), 2., 3), 16);
        assert!(interval(10., Some(12), 42., 3) > 25);
        assert_eq!(interval(400., None, 2., 3), 250);
    }

    #[test]
    fn fractional_frames_do_not_reduce_40hz_to_30hz() {
        let mut last = 1000;
        let mut count = 0;
        for frame in 1..=60 {
            if let Some(t) = due(last, 1000 + frame * 1000 / 60, 25) {
                last = t;
                count += 1;
            }
        }
        assert_eq!(count, 40);
        assert_eq!(due(last, 5000, 25), Some(5000));
        assert_eq!(due(5000, 5016, 25), None);
    }

    #[test]
    fn proximity_has_separate_enter_and_exit_thresholds() {
        assert!(!relevant(105. * 105., 100., false));
        assert!(relevant(105. * 105., 100., true));
        assert!(!relevant(116. * 116., 100., true));
    }
}
