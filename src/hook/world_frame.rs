//! Bound optional world streaming work without pacing player input, vehicle claims or damage.
use std::time::Duration;

/// Rate-limit only optional ambient pool walks when the previous scan
/// exceeded the frame budget. Player and mission updates use separate clocks.
pub(super) fn scan_delay_ms(cost_us: u128, dt: f32, peers: usize) -> u64 {
    match (cost_us, dt >= 0.024, peers) {
        (3500.., _, _) | (1800.., true, _) => 160,
        (1800.., _, _) | (900.., true, _) | (900.., _, 4..) => 125,
        _ => 0,
    }
}

pub(super) struct SpawnBudget {
    left: usize,
    by_kind: [usize; 2],
    time_left: Duration,
}

impl SpawnBudget {
    pub(super) fn new(dt: f32, peers: usize) -> Self {
        // At least one request can run even after a hitch. Never repay missed frames in a burst.
        let (attempts, micros) = if dt >= 0.024 {
            (1, 350)
        } else if dt >= 0.018 || peers >= 4 {
            (2, 550)
        } else if dt >= 0.012 {
            (3, 750)
        } else {
            (3, 450)
        };
        Self {
            left: attempts,
            by_kind: [2, 2],
            time_left: Duration::from_micros(micros),
        }
    }

    pub(super) fn exhausted(&self) -> bool {
        self.left == 0 || self.time_left.is_zero()
    }

    pub(super) fn allows(&self, vehicle: bool) -> bool {
        !self.exhausted() && self.by_kind[vehicle as usize] > 0
    }

    /// The engine call itself is not interruptible. Charge failures and streaming misses too.
    pub(super) fn charge(&mut self, vehicle: bool, elapsed: Duration) {
        self.left = self.left.saturating_sub(1);
        let count = &mut self.by_kind[vehicle as usize];
        *count = count.saturating_sub(1);
        self.time_left = self.time_left.saturating_sub(elapsed);
    }
}

// Older requests eventually outrank even mission retries for unavailable models.
/// Score closest approach over two seconds without giving distant fast
/// objects priority over the immediate surroundings. No extra pool reads.
pub(super) fn approach_sq(
    center: [f32; 3],
    velocity: [f32; 3],
    target: [f32; 3],
    motion: [f32; 3],
) -> f32 {
    let x = target[0] - center[0];
    let y = target[1] - center[1];
    let d = x * x + y * y;
    let vx = motion[0] - velocity[0];
    let vy = motion[1] - velocity[1];
    let vv = vx * vx + vy * vy;
    if d <= 400.0 || !(0.25..=40000.0).contains(&vv) {
        return d;
    }
    let t = (-(vx * x + vy * y) / vv).clamp(0.0, 2.0);
    ((x + t * vx).powi(2) + (y + t * vy).powi(2))
        .max(400.0)
        .max(d * 0.25)
}

#[test]
fn prioritize_approaching_objects_without_displacing_nearby_ones() {
    let score = |x, v| approach_sq([0.; 3], [5., 0., 0.], [x, 0., 0.], [v, 0., 0.]);
    assert!(score(50., -15.) < score(40., 12.));
    assert!(score(15., 10.) < score(50., -15.));
    assert_eq!(score(50., f32::NAN), 2500.);
}

pub(super) fn priority(mission: bool, waiting: u16) -> (u8, std::cmp::Reverse<u16>) {
    let class = if waiting >= 12 {
        0
    } else if mission {
        1
    } else {
        2
    };
    (class, std::cmp::Reverse(waiting / 4))
}

#[derive(Clone, Debug, Default)]
pub(super) struct MotionClock {
    last: Option<u32>,
    skipped: f32,
}

impl MotionClock {
    /// Spread slow distant poses across 32 ms buckets. Accumulate the skipped dt so
    /// movement converges at the same rate. Health, claims and flags run separately.
    pub(super) fn step(&mut self, id: u32, now: u32, dt: f32, distant: bool) -> Option<f32> {
        let phase = id.wrapping_mul(0x9e37_79b9) >> 27;
        let bucket = |t: u32| t.wrapping_add(phase) / 32;
        if distant && self.last.is_some_and(|last| bucket(last) == bucket(now)) {
            self.skipped = (self.skipped + dt).min(0.1);
            return None;
        }
        let step = (dt + std::mem::take(&mut self.skipped)).min(0.1);
        self.last = Some(now);
        Some(step)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expensive_scans_back_off_for_two_to_five_players_and_recover() {
        for peers in 1..=4 {
            assert_eq!(scan_delay_ms(500, 0.016, peers), 0);
            assert_eq!(scan_delay_ms(4000, 0.033, peers), 160);
            assert_eq!(scan_delay_ms(1800, 0.016, peers), 125);
            assert_eq!(scan_delay_ms(400, 0.016, peers), 0);
        }
        assert_eq!(scan_delay_ms(1000, 0.016, 4), 125);
        assert_eq!(scan_delay_ms(1000, 0.016, 1), 0);
    }

    #[test]
    fn budgets_count_unloaded_models_and_stop_after_expensive_calls() {
        for (dt, peers, expected) in [(0.016, 1, 3), (0.016, 4, 2), (0.020, 1, 2), (0.034, 4, 1)] {
            let mut budget = SpawnBudget::new(dt, peers);
            let mut attempts = 0;
            for i in 0..128 {
                let vehicle = i % 2 == 0;
                if budget.allows(vehicle) {
                    budget.charge(vehicle, Duration::from_micros(20));
                    attempts += 1;
                }
            }
            assert_eq!(attempts, expected);
            let mut budget = SpawnBudget::new(dt, peers);
            budget.charge(false, Duration::from_millis(2));
            assert!(budget.exhausted());
        }
    }

    #[test]
    fn stalled_mission_retries_cannot_starve_ambient_traffic() {
        assert!(priority(true, 0) < priority(false, 0));
        for peers in [1, 4] {
            let mut waits = [0u16; 48];
            let mut ready = [false; 48];
            for frame in 0..90 {
                let mut order: Vec<_> = (0..48).filter(|&i| !ready[i]).collect();
                for &i in &order {
                    waits[i] += 1;
                }
                order.sort_unstable_by_key(|&i| (priority(i < 12, waits[i]), i));
                let mut budget =
                    SpawnBudget::new(if frame % 4 == 0 { 0.032 } else { 0.016 }, peers);
                for i in order {
                    if budget.allows(i % 2 == 0) {
                        budget.charge(i % 2 == 0, Duration::from_micros(60));
                        waits[i] = 0;
                        ready[i] = i >= 12;
                    }
                }
            }
            assert!(ready[12..].iter().all(|&v| v));
        }
    }

    #[test]
    fn distant_motion_keeps_elapsed_time_and_wakes_immediately() {
        let mut clock = MotionClock::default();
        let dt = 0.008;
        let mut steps = 0;
        let mut seconds = 0.;
        let start = u32::MAX - 400;
        for i in 0..=125 {
            let now = start.wrapping_add(i * 8);
            if let Some(elapsed) = clock.step(73, now, dt, i < 125) {
                steps += 1;
                seconds += elapsed;
            } else {
                assert_ne!(i, 125);
            }
        }
        assert!((31..=34).contains(&steps));
        assert!((seconds - 1.008).abs() < 0.001);
        assert!(
            clock
                .step(73, start.wrapping_add(1008), dt, false)
                .is_some()
        );
    }
}

pub(super) fn ambient_due(now: u64, next: u64, elapsed_us: u128, crowded: bool) -> bool {
    now >= next && ((!crowded && elapsed_us < 2800) || now - next >= 55)
}

// Fixed game-thread cache, with no heap allocation or locks on steering updates.
pub(super) fn wheel_angle(
    vehicle: u64,
    tick: u64,
    dt: f32,
    input: f32,
    speed: f32,
    yaw: f32,
) -> f32 {
    thread_local! { static LAST:std::cell::Cell<[(u64,u64,f32);8]>=const{std::cell::Cell::new([(0,0,0.);8])}; }
    let raw = if input.is_finite() {
        input.clamp(-1., 1.)
    } else {
        0.
    };
    let ang_vel = [0., 0., yaw.to_radians()];
    // Yaw fallback adapted from larp-gta6-coop 34ff2a8, coop-mod/src/world_sync.rs.
    let goal = if raw.abs() < 0.003 && speed > 0.4 && ang_vel[2].is_finite() {
        (ang_vel[2] * 0.50).clamp(-1.0, 1.0)
    } else {
        raw
    };
    LAST.with(|cache| {
        let mut rows = cache.get();
        let idx = rows
            .iter()
            .position(|v| v.0 == vehicle)
            .unwrap_or_else(|| rows.iter().enumerate().min_by_key(|(_, v)| v.1).unwrap().0);
        let (id, then, prev) = rows[idx];
        let value = if id == vehicle && tick.wrapping_sub(then) < 6 && dt.is_finite() {
            prev + (goal - prev) * (1. - (-dt.clamp(0.001, 0.08) * 24.).exp())
        } else {
            goal
        };
        rows[idx] = (vehicle, tick, value);
        cache.set(rows);
        value
    })
}
#[test]
fn latency_sensitive_controls() {
    assert!(!ambient_due(103, 100, 5000, false));
    assert!(ambient_due(155, 100, 5000, true));
    assert!(!ambient_due(100, 115, 0, false));
    assert_eq!(wheel_angle(1, 1, 0.03, 0., 0., 0.), 0.);
    let mid = wheel_angle(1, 2, 0.03, 0.5, 12., 15.);
    assert!(mid > 0. && mid < 0.5);
    assert_eq!(wheel_angle(2, 2, 0.03, -0.5, 12., 15.), -0.5);
    assert!(wheel_angle(3, 3, 0.03, 0., 10., 20.) > 0.);
}
