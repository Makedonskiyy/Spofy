//! Frame-local proximity queries. No entity addresses are reused across scans.
use super::{RvaTable, visit_pool_positions};

#[inline]
pub(super) fn distance_squared(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    dx * dx + dy * dy + dz * dz
}

type Hit = (f32, u64);
fn order(a: &Hit, b: &Hit) -> std::cmp::Ordering {
    // Full pool scans visit ascending addresses. Keep the original stable tie order.
    a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1))
}

fn trim(row: &mut Vec<Hit>, limit: usize) {
    if row.len() > limit {
        row.select_nth_unstable_by(limit, order);
        row.truncate(limit);
    }
}

/// Keep each player's independent quota, including when their search radii overlap.
/// A crowded street near the host cannot displace all of a guest's neighbours.
pub(crate) fn around_players(
    base: u64,
    rvas: &RvaTable,
    pool: u64,
    centers: &[[f32; 3]],
    radius: f32,
    exclude: &[u64],
    limit: usize,
) -> Vec<Vec<Hit>> {
    if centers.is_empty() || limit == 0 {
        return Vec::new();
    }
    let capacity = limit.saturating_mul(2).min(32768);
    let mut rows: Vec<_> = centers
        .iter()
        .map(|_| Vec::with_capacity(capacity))
        .collect();
    let radius2 = radius * radius;
    visit_pool_positions(base, rvas, pool, exclude, None, |ent, pos| {
        for (center, row) in centers.iter().zip(&mut rows) {
            let d2 = distance_squared(pos, *center);
            if d2 <= radius2 {
                row.push((d2.sqrt(), ent));
                if row.len() == capacity {
                    trim(row, limit);
                }
            }
        }
        true
    });
    for row in &mut rows {
        trim(row, limit);
        row.sort_unstable_by(order);
    }
    rows
}

/// The collision guard needs an unordered set. Reuse its storage and validate
/// only the nearest transforms through a single page cache.
pub(crate) fn collision_candidates(
    base: u64,
    rvas: &RvaTable,
    center: [f32; 3],
    radius: f32,
    out: &mut Vec<(u64, [f32; 3])>,
) {
    const LIMIT: usize = 128;
    let radius2 = radius * radius;
    out.clear();
    let trim_cars = |cars: &mut Vec<(u64, [f32; 3])>| {
        if cars.len() > LIMIT {
            cars.select_nth_unstable_by(LIMIT, |a, b| {
                distance_squared(a.1, center)
                    .total_cmp(&distance_squared(b.1, center))
                    .then_with(|| a.0.cmp(&b.0))
            });
            cars.truncate(LIMIT);
        }
    };
    visit_pool_positions(base, rvas, rvas.vehicle_pool, &[], None, |ent, pos| {
        if distance_squared(pos, center) <= radius2 {
            out.push((ent, pos));
            if out.len() == LIMIT * 2 {
                trim_cars(out);
            }
        }
        true
    });
    trim_cars(out);
    let mut reader = super::FastSafeReader::new();
    out.retain_mut(|(ent, pos)| {
        let Some((_, _, _, validated)) =
            super::read_entity_basis_and_pos_with_reader(&mut reader, *ent, rvas)
        else {
            return false;
        };
        *pos = validated;
        true
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trainer::{find_nearby_entities_in_pool, pack_sector_pos};
    use std::time::Instant;

    // Memory-backed test pool using the same flag, position and slot reads as the game.
    fn with_scene(count: usize, test: impl FnOnce(u64, &RvaTable, &[u64])) {
        let mut r = RvaTable::default();
        r.loaded = true;
        r.ped_right_vec = 0x40;
        r.ped_forward_vec = 0x50;
        r.ped_up_vec = 0x60;
        r.ped_pos_packed = 0x70;
        r.pool_storage = 0;
        r.pool_flags = 8;
        r.pool_max_count = 16;
        r.pool_elem_size = 20;
        let mut entities = vec![[0u8; 144]; count];
        let mut ids = Vec::new();
        let mut flags = vec![1u32; count];
        for (i, ent) in entities.iter_mut().enumerate() {
            ent[0..8].copy_from_slice(&0x140001234u64.to_le_bytes());
            let mut pos = [(i % 61) as f32 - 30., (i / 61) as f32 - 12., (i % 3) as f32];
            if i == 9 {
                pos[2] = f32::NAN;
            }
            if i == 12 * 61 + 30 {
                ent[0x50..0x54].copy_from_slice(&f32::NAN.to_le_bytes());
            }
            if i % 19 == 0 {
                flags[i] = 0;
            }
            for (dst, word) in ent[112..128].chunks_exact_mut(4).zip(pack_sector_pos(pos)) {
                dst.copy_from_slice(&word.to_le_bytes());
            }
            if i % 117 == 1 {
                ids.push(ent.as_ptr() as u64);
            }
        }
        let mut hdr = [0u8; 56];
        hdr[..8].copy_from_slice(&(entities.as_ptr() as u64).to_le_bytes());
        hdr[8..16].copy_from_slice(&(flags.as_ptr() as u64).to_le_bytes());
        hdr[16..20].copy_from_slice(&(count as u32).to_le_bytes());
        hdr[20..24].copy_from_slice(&144u32.to_le_bytes());
        let pool = hdr.as_ptr() as u64;
        let base = 0x1000;
        r.vehicle_pool = (&pool as *const u64 as u64) - base;
        test(base, &r, &ids);
        std::hint::black_box((&entities, &hdr, &pool, &flags));
    }

    #[test]
    fn two_to_five_people_keep_independent_nearest_lists() {
        with_scene(2048, |base, r, exclude| {
            let centers = [
                [0., 0., 0.],
                [-22., 3., 1.],
                [25., -10., 2.],
                [0., 0., 0.],
                [8., 24., 1.],
            ];
            for people in 1..=5 {
                for limit in [1, 24, 32, 128] {
                    let actual = around_players(
                        base,
                        r,
                        r.vehicle_pool,
                        &centers[..people],
                        24.,
                        exclude,
                        limit,
                    );
                    assert_eq!(actual.len(), people);
                    for (row, &center) in actual.iter().zip(&centers) {
                        let baseline = find_nearby_entities_in_pool(
                            base,
                            r,
                            r.vehicle_pool,
                            center,
                            24.,
                            exclude,
                            limit,
                        );
                        assert_eq!(*row, baseline);
                    }
                }
            }
            let mut scratch = Vec::new();
            for radius in [100., 3., 0.] {
                collision_candidates(base, r, centers[0], radius, &mut scratch);
                let mut baseline = find_nearby_entities_in_pool(
                    base,
                    r,
                    r.vehicle_pool,
                    centers[0],
                    radius,
                    &[],
                    128,
                );
                let before_validation = baseline.len();
                baseline
                    .retain(|&(_, ent)| super::super::read_entity_basis_and_pos(ent, r).is_some());
                if radius >= 3. {
                    assert!(baseline.len() < before_validation);
                }
                baseline.sort_unstable_by_key(|h| h.1);
                scratch.sort_unstable_by_key(|h| h.0);
                assert_eq!(scratch.len(), baseline.len());
                for ((id, pos), (d, ent)) in scratch.iter().zip(baseline) {
                    assert_eq!((*id, distance_squared(*pos, centers[0]).sqrt()), (ent, d));
                }
            }
        });
    }

    #[test]
    #[ignore = "local CPU comparison, not an FPS estimate"]
    fn measure_shared_scans() {
        with_scene(2048, |base, r, exclude| {
            let centers = [
                [0., 0., 0.],
                [-22., 3., 1.],
                [25., -10., 2.],
                [-25., -10., 1.],
                [8., 24., 1.],
            ];
            for n in [1, 2, 3, 4, 5] {
                let batch =
                    || around_players(base, r, r.vehicle_pool, &centers[..n], 24., exclude, 32);
                let old = || {
                    centers[..n]
                        .iter()
                        .map(|&center| {
                            find_nearby_entities_in_pool(
                                base,
                                r,
                                r.vehicle_pool,
                                center,
                                24.,
                                exclude,
                                32,
                            )
                        })
                        .collect::<Vec<_>>()
                };
                assert_eq!(old(), batch());
                let mut times = [Vec::new(), Vec::new()];
                for i in 0..31 {
                    for j in [i % 2, 1 - i % 2] {
                        let start = Instant::now();
                        std::hint::black_box(if j == 0 { old() } else { batch() });
                        times[j].push(start.elapsed().as_micros());
                    }
                }
                for v in &mut times {
                    v.sort_unstable();
                }
                eprintln!(
                    "anchors={n} separate={}us shared={}us",
                    times[0][15], times[1][15]
                );
            }
        });
    }
}
