//! Bounded HUD history in logical pixels, independent of frame rate.
use std::time::Instant;

#[derive(Clone, Copy)]
struct Sample {
    key: u64,
    time: Instant,
    point: [f32; 2],
    width: i32,
}
#[derive(Default)]
pub(super) struct History([Option<Sample>; 24]);

impl History {
    pub(super) fn track(
        &mut self,
        key: u64,
        point: [f32; 2],
        width: i32,
        edge: bool,
        now: Instant,
    ) -> [f32; 2] {
        let i = self
            .0
            .iter()
            .position(|v| v.is_some_and(|s| s.key == key))
            .unwrap_or_else(|| {
                self.0
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, s)| s.map(|r| r.time))
                    .unwrap()
                    .0
            });
        let mut result = point;
        if let Some(old) = self.0[i].filter(|s| s.key == key && s.width == width) {
            let dt = now.saturating_duration_since(old.time).as_secs_f32();
            let dist = (point[0] - old.point[0]).hypot(point[1] - old.point[1]);
            if dt < 0.24 && (edge || dist < 180.) {
                let rate = if edge { 17. } else { 22. + dist.min(70.) };
                let alpha = 1. - (-dt * rate).exp();
                result = std::array::from_fn(|j| old.point[j] + (point[j] - old.point[j]) * alpha);
            }
        }
        if edge
            && self.0[i].is_none_or(|s| {
                s.key != key
                    || s.width != width
                    || now.saturating_duration_since(s.time).as_secs_f32() >= 0.24
            })
        {
            result[0] = 10.;
        }
        self.0[i] = Some(Sample {
            key,
            time: now,
            point: result,
            width,
        });
        result
    }
}
pub(super) fn key(label: &str, id: u32) -> u64 {
    if id != 0 {
        return id as u64;
    }
    label.bytes().fold(0xcbf29ce484222325u64, |h, c| {
        (h ^ u64::from(c)).wrapping_mul(1099511628211)
    })
}

pub(super) fn slot(
    wanted: i32,
    bounds: [i32; 2],
    x: i32,
    w: i32,
    h: i32,
    used: &[[i32; 3]],
) -> Option<i32> {
    let [lo, hi] = bounds;
    let gap = h + 6;
    let fits = |y: i32| {
        (lo..=hi).contains(&y)
            && used
                .iter()
                .all(|&[a, b, t]| x + w + 6 <= a || x >= b + 6 || (t - y).abs() >= gap)
    };
    if fits(wanted) {
        return Some(wanted);
    }
    used.iter()
        .flat_map(|p| [p[2] + gap, p[2] - gap])
        .filter(|&y| fits(y))
        .min_by_key(|y| (wanted - y).abs())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tracks_and_resets_after_warp() {
        let mut history = History::default();
        let now = Instant::now();
        history.track(1, [10., 15.], 1920, false, now);
        let x = history.track(
            1,
            [20., 15.],
            1920,
            false,
            now + std::time::Duration::from_millis(16),
        )[0];
        assert!(x > 10. && x < 20.);
        assert_eq!(history.track(1, [900., 15.], 1920, false, now)[0], 900.);
    }
    #[test]
    fn five_neighbours_fit_each_side() {
        for center in [100, 540, 940] {
            let mut used = Vec::new();
            for x in [20, 920] {
                for _ in 0..5 {
                    let y = slot(center, [100, 940], x, 165, 32, &used).unwrap();
                    assert!(used.iter().all(|p| p[0] != x || (p[2] - y).abs() >= 38));
                    used.push([x, x + 165, y]);
                }
            }
        }
    }
}
