//! Passenger entry uses the game's task first. Only the game thread touches entities.
use super::*;

const ENTRY_MS: u64 = 4_000;

#[derive(Clone, Copy)]
pub(super) struct Pending {
    peer: u32,
    veh: u64,
    ped: u64,
    seat: i32,
    since: u64,
    notify: bool,
}

// Exchanging slots zero and driver is its own inverse, including for nonzero
// driver slots. Rotation by driver+1 aliases seats on multi-seat vehicles.
pub(super) fn seat_slot(index: i32, driver: i32, count: i32) -> Option<i32> {
    if !(0..count.min(16)).contains(&index) || !(0..count.min(16)).contains(&driver) {
        return None;
    }
    Some(if index == 0 {
        driver
    } else if index == driver {
        0
    } else {
        index
    })
}

fn distance_speed(base: u64, rvas: &RvaTable, ped: u64, veh: u64) -> Option<(f32, f32)> {
    let (_, _, _, a) = trainer::read_entity_basis_and_pos(ped, rvas)?;
    let (_, _, _, b) = trainer::read_entity_basis_and_pos(veh, rvas)?;
    let d = (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2]);
    let v = read_entity_velocity_direct(base, rvas, veh).unwrap_or_default();
    let speed = v[0].hypot(v[1]).hypot(v[2]);
    (d.is_finite() && speed.is_finite()).then_some((d, speed))
}

// The vehicle pointer can outlive the seat attachment. Only bridge brief
// misses, and never extend the grace period on another failed read.
pub(super) fn confirmed_recently(last: &mut u64, now: u64, actual: i32) -> bool {
    if actual >= 0 {
        *last = now;
        true
    } else {
        now.saturating_sub(*last) <= 250
    }
}

pub(super) fn seat_for(
    base: u64,
    rvas: &RvaTable,
    veh: u64,
    ped: u64,
    requested: i32,
) -> Option<i32> {
    let (mask, count) = read_veh_occupied_seats_mask(base, rvas, veh, &[ped]);
    let seat = crate::coop::resolve_conflict_free_passenger_seat(
        requested.clamp(1, 15) as i8,
        mask,
        count.min(8),
    );
    (seat > 0).then_some(i32::from(seat))
}

pub(super) fn start(
    base: u64,
    rvas: &RvaTable,
    ped: u64,
    veh: u64,
    peer: u32,
    requested: i32,
    notify: bool,
) {
    if read_ped_vehicle_ptr(base, rvas, ped).is_some()
        || peer == 0
        || !trainer::is_entity_live_in_pool(base, rvas, rvas.vehicle_pool, veh)
    {
        return;
    }
    let Some(seat) = seat_for(base, rvas, veh, ped, requested) else {
        if notify {
            push_coop_toast(
                "Online".into(),
                if crate::i18n::active_language().starts_with("ru") {
                    "Нет свободных пассажирских мест"
                } else {
                    "No free passenger seat"
                }
                .into(),
            )
        }
        return;
    };
    let Some((dist, speed)) = distance_speed(base, rvas, ped, veh) else {
        return;
    };
    let Ok(mut slot) = COOP_LOCAL_NATURAL_BOARD.try_lock() else {
        return;
    };
    if slot.is_some() {
        return;
    }
    ensure_warped_vehicle_ready(base, rvas, veh);
    let animated = should_use_natural_passenger_entry(dist, speed, 0)
        && try_task_enter_vehicle_natural(base, rvas, ped, veh, seat);
    if animated || warp_local_ped_into_vehicle(base, rvas, veh, seat) {
        *slot = Some(Pending {
            peer,
            veh,
            ped,
            seat,
            since: hook_monotonic_ms(),
            notify,
        });
        if !animated
            && read_ped_vehicle_ptr(base, rvas, ped) == Some(veh)
            && read_ped_seat_index_in_veh(base, rvas, veh, ped) > 0
        {
            crate::coop::set_ride_along_peer(peer);
        }
    }
}

pub(super) fn step(base: u64, rvas: &RvaTable) {
    let Ok(mut slot) = COOP_LOCAL_NATURAL_BOARD.try_lock() else {
        return;
    };
    let Some(p) = slot.take() else { return };
    if read_local_ped(base, rvas) != Some(p.ped)
        || !trainer::is_entity_live_in_pool(base, rvas, rvas.vehicle_pool, p.veh)
        || crate::coop::driver_for_vehicle(p.veh) != Some(p.peer)
    {
        return;
    }
    let elapsed = hook_monotonic_ms().saturating_sub(p.since);
    if let Some(veh) = read_ped_vehicle_ptr(base, rvas, p.ped) {
        if veh != p.veh {
            return;
        }
        let seat = read_ped_seat_index_in_veh(base, rvas, veh, p.ped);
        if seat > 0 {
            crate::coop::set_ride_along_peer(p.peer);
            if p.notify {
                push_coop_toast(
                    "Online".into(),
                    if crate::i18n::active_language().starts_with("ru") {
                        "Вы на пассажирском месте"
                    } else {
                        "Passenger seat occupied"
                    }
                    .into(),
                )
            }
            return;
        }
        // A vehicle pointer may appear before the seat manager has attached the ped.
        if seat == 0 {
            return;
        }
    }
    let Some((dist, speed)) = distance_speed(base, rvas, p.ped, p.veh) else {
        return;
    };
    if should_use_natural_passenger_entry(dist, speed, elapsed) {
        *slot = Some(p);
    } else if dist <= 12.0
        && let Some(seat) = seat_for(base, rvas, p.veh, p.ped, p.seat)
        && warp_local_ped_into_vehicle(base, rvas, p.veh, seat)
        && read_ped_vehicle_ptr(base, rvas, p.ped) == Some(p.veh)
        && read_ped_seat_index_in_veh(base, rvas, p.veh, p.ped) > 0
    {
        crate::coop::set_ride_along_peer(p.peer);
    }
}

pub(super) fn waiting(veh: u64) -> Option<(u32, i8)> {
    COOP_LOCAL_NATURAL_BOARD
        .try_lock()
        .ok()?
        .as_ref()
        .filter(|p| p.veh == veh)
        .map(|p| (p.peer, p.seat as i8))
}

pub(super) fn keep_entering(dist: f32, speed: f32, elapsed_ms: u64) -> bool {
    dist.is_finite()
        && speed.is_finite()
        && (0.0..=8.0).contains(&dist)
        && (0.0..3.0).contains(&speed)
        && elapsed_ms < ENTRY_MS
}

/// Swap the occupants in one game tick, without moving or respawning the vehicle.
/// Never use the engine's "any passenger seat" fallback during a handoff.
#[cfg(feature = "coop")]
pub(super) fn exchange(
    base: u64,
    rvas: &RvaTable,
    veh: u64,
    local: u64,
    peer: u64,
    seat: i8,
    driving: bool,
) -> bool {
    if veh <= 0x10000
        || local == peer
        || !(1..=7).contains(&seat)
        || rvas.fn_set_ped_into_vehicle_direct == 0
        || rvas.fn_get_ped_seat_warp_comp == 0
        || rvas.fn_ped_detach_from_vehicle == 0
        || !trainer::is_entity_live_in_pool(base, rvas, rvas.vehicle_pool, veh)
        || ![local, peer].into_iter().all(|ped| {
            ped > 0x10000 && trainer::is_entity_live_in_pool(base, rvas, rvas.ped_pool, ped)
        })
    {
        return false;
    }
    let (old, new) = if driving {
        (peer, local)
    } else {
        (local, peer)
    };
    let seated = |ped, idx| {
        read_ped_vehicle_ptr(base, rvas, ped) == Some(veh)
            && read_ped_seat_index_in_veh(base, rvas, veh, ped) == idx
    };
    if !seated(old, 0) || !seated(new, seat) {
        return false;
    }
    let driver = resolve_driver_seat_idx(base, rvas, veh);
    let count = read_veh_max_seats(base, rvas, veh);
    let Some(passenger) = seat_slot(i32::from(seat), driver, count) else {
        return false;
    };
    // Same native ABI as warp_any_ped_into_vehicle. Exactly two known seats.
    let set_into: extern "system" fn(u64, u64, u8, i32) =
        unsafe { std::mem::transmute((base + rvas.fn_set_ped_into_vehicle_direct) as usize) };
    detach_ped_from_vehicle(base, rvas, new);
    detach_ped_from_vehicle(base, rvas, old);
    set_into(new, veh, 0, driver);
    if seated(new, 0) {
        set_into(old, veh, 0, passenger);
        if seated(old, seat) && seated(new, 0) {
            if driving {
                ensure_warped_vehicle_ready(base, rvas, veh);
            }
            if let Ok(mut slot) = COOP_LOCAL_NATURAL_BOARD.try_lock() {
                *slot = None;
            }
            if let Ok(mut timers) = COOP_PEER_BOARDING_SINCE.try_lock() {
                timers.retain(|t| t.1 != peer);
            }
            return true;
        }
    }
    // A model may reject a particular slot. Restore the pilot first.
    for ped in [old, new] {
        if read_ped_vehicle_ptr(base, rvas, ped) == Some(veh) {
            detach_ped_from_vehicle(base, rvas, ped);
        }
    }
    set_into(old, veh, 0, driver);
    set_into(new, veh, 0, passenger);
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lost_seat_attachment_does_not_stay_cached_forever() {
        let mut last = 0;
        assert!(confirmed_recently(&mut last, 700, 2));
        assert!(confirmed_recently(&mut last, 920, -1));
        assert!(!confirmed_recently(&mut last, 951, -1));
        assert!(confirmed_recently(&mut last, 960, 1));
    }

    #[test]
    fn every_layout_round_trips_without_aliasing_the_pilot() {
        for n in 1..=16 {
            for driver in 0..n {
                for seat in 0..n {
                    let slot = seat_slot(seat, driver, n).unwrap();
                    assert_eq!(slot == driver, seat == 0);
                    assert_eq!(
                        normalize_internal_seat_to_coop_seat(slot, driver, n),
                        seat as i8
                    );
                }
                assert_eq!(seat_slot(n, driver, n), None);
            }
        }
        assert_eq!(seat_slot(1, 0, 1), None);
        assert_eq!(seat_slot(-1, 0, 4), None);
    }

    #[test]
    fn named_driver_streaming_never_binds_a_nearby_pickup() {
        let pos = [100., 10., 4.];
        assert_eq!(
            resolve_shared_vehicle_target_ex(
                2,
                1,
                3,
                pos,
                1,
                0x20000,
                Some(pos),
                None,
                &[(4, 0x30000, pos)]
            ),
            None
        );
        assert_eq!(
            resolve_shared_vehicle_target_ex(
                2,
                1,
                3,
                pos,
                1,
                0x20000,
                Some(pos),
                None,
                &[(3, 0x40000, pos)]
            ),
            Some((0x40000, 1))
        );
    }

    #[test]
    fn full_vehicle_or_no_cabin_never_produces_a_phantom_seat() {
        use crate::coop::resolve_conflict_free_passenger_seat as seat;
        for n in 0..=16 {
            let full = ((1u32 << n) - 1) as u16;
            assert_eq!(seat(1, full, n), -1);
            if n > 1 {
                assert_eq!(seat(1, full & !2, n), 1)
            }
        }
        assert_eq!(seat(1, 0, 1), -1);
    }
}
