use super::super::world_sync_list_digest;
use super::world_cadence;
use menyoo_mp_proto::{
    WORLD_ENT_FLAG_HAS_DRIVER, WORLD_ENT_FLAG_MISSION, WORLD_ENT_FLAG_VEH_ON_FIRE,
    WS_PED_FLAG_IN_COMBAT, WorldSyncCadence, WorldSyncDeltaFilter, WorldSyncEntity,
    WorldSyncPedCandidate, decode_world_sync, encode_world_sync_chunks,
};

fn entity(id: u32, x: f32, speed: f32, vehicle: bool) -> WorldSyncEntity {
    WorldSyncEntity {
        net_id: id,
        model_hash: 100 + id as u64,
        pos: [x, 20., 2.],
        vel: [0., speed, 0.],
        is_veh: vehicle,
        flags: if vehicle && speed != 0. {
            WORLD_ENT_FLAG_HAS_DRIVER
        } else {
            0
        },
        ..Default::default()
    }
}

#[test]
fn shared_delta_tracks_every_observer_and_survives_a_lost_refresh() {
    // Simulate 10 s of snapshots, including a lost parked refresh for the last guest.
    for room in [2, 5] {
        let mut observers = vec![[0., 20., 2.]; room];
        observers[1][0] = 4.;
        if room == 5 {
            observers[4][0] = 88.;
        }
        let mut cars: Vec<_> = (1..=16).map(|id| entity(id, -90., 0., true)).collect();
        cars.extend((17..=24).map(|id| entity(id, -88., 2., true)));
        cars.push(entity(25, 10., 2., true));
        cars.push(entity(26, -90., 2., true));
        cars[25].flags |= WORLD_ENT_FLAG_MISSION;
        let mut peds: Vec<_> = (27..=42).map(|id| entity(id, 88., 1., false)).collect();
        let mut filter = WorldSyncDeltaFilter::default();
        let mut baseline = WorldSyncDeltaFilter::default();
        let mut last = vec![[None; 43]; room - 1];
        let mut bytes = [0usize; 2];
        let mut dropped = false;
        for frame in 0..=100 {
            let time = frame * 100;
            for e in cars.iter_mut().chain(&mut peds) {
                e.pos[1] = 20. + time as f32 * 0.001 * e.vel[1];
            }
            if let Some((v, p)) = baseline.filter_delta_with_caps(&cars, &peds, 32, 32, time) {
                bytes[0] += encode_world_sync_chunks(77, &v, &p)
                    .iter()
                    .map(Vec::len)
                    .sum::<usize>();
            }
            let (v, p) = filter
                .filter_delta_with_cadence(&cars, &peds, 32, 32, time, |e| {
                    world_cadence(e, &observers, &[], Some(40))
                })
                .unwrap();
            let packets = encode_world_sync_chunks(77, &v, &p);
            if frame == 0 {
                assert_eq!(packets.len(), 2);
            }
            for packet in packets {
                bytes[1] += packet.len();
                let (host, decoded) = decode_world_sync(&packet).unwrap();
                assert_eq!(host, 77);
                for (guest, history) in last.iter_mut().enumerate() {
                    if guest == room - 2
                        && frame > 0
                        && !dropped
                        && decoded.iter().any(|e| e.net_id == 3)
                    {
                        dropped = true;
                        continue;
                    }
                    for e in &decoded {
                        history[e.net_id as usize] = Some((time, *e));
                    }
                }
            }
            for (guest, history) in last.iter().enumerate() {
                for e in cars.iter().chain(&peds) {
                    let (received, remote) = history[e.net_id as usize].unwrap();
                    let age = time - received;
                    assert!(age < 2500, "expired ID {}", e.net_id);
                    assert_eq!(remote.flags, e.flags);
                    if guest == 0 && room == 5 && e.net_id >= 25 {
                        assert_eq!(age, 0, "mission, nearby or close to the fifth player");
                    }
                    if e.vel[1] > 0. {
                        assert!(age <= 300);
                        let predicted = remote.pos[1] + remote.vel[1] * age as f32 / 1000.;
                        assert!((predicted - e.pos[1]).abs() < 0.01);
                    }
                }
            }
        }
        assert!(dropped);
        assert!(bytes[1] < bytes[0]);
        eprintln!(
            "room={room} baseline_bytes={} adaptive_bytes={}",
            bytes[0], bytes[1]
        );
    }
}

#[test]
fn slow_traffic_at_120ms_survives_one_missing_packet_without_a_snap() {
    // 60 Hz render, 125 ms world clock, 60 ms one way. Sample the actual guest buffer.
    let mut filter = WorldSyncDeltaFilter::default();
    let mut jitter = menyoo_mp_proto::WorldSyncJitterSlot::new();
    let mut car = entity(1, -92., 2., true);
    let mut next = 1000;
    let mut samples = 0;
    let mut previous = None;
    let mut worst = 0.0_f32;
    for frame in 0..=360 {
        let now = 1060 + frame * 1000 / 60;
        while next + 60 <= now {
            car.pos[1] = 20. + (next - 1000) as f32 * 0.002;
            let tx = filter.filter_delta_with_cadence(&[car], &[], 16, 16, next, |e| {
                world_cadence(e, &[[0., 20., 2.], [5., 20., 2.]], &[], Some(120))
            });
            if let Some((v, p)) = tx {
                samples += 1;
                if samples != 10 {
                    let packet = encode_world_sync_chunks(77, &v, &p);
                    let e = decode_world_sync(&packet[0]).unwrap().1[0];
                    jitter.push(next + 60, e.pos, e.vel, e.heading_deg);
                }
            }
            next += 125;
        }
        let y = jitter.sample_world_motion(now, true).unwrap().pos[1];
        if frame > 12 {
            let ideal = 20. + (now - 1170) as f32 * 0.002;
            worst = worst.max((ideal - y).abs());
            if let Some(last) = previous {
                let step: f32 = y - last;
                assert!(
                    (-0.001..=0.085).contains(&step),
                    "frame={frame} step={step}"
                );
            }
            previous = Some(y);
        }
    }
    assert!(worst < 0.12, "worst error {worst}");
    assert_eq!(samples, 25);
    jitter.sample_world_motion(7080, false);
    assert_eq!(jitter.buffer.max_extrapolation_ms(), 220);
    eprintln!("120ms: samples={samples}, worst_m={worst}");
}

#[test]
fn urgent_changes_bypass_motion_pacing_and_digest() {
    let observers = [[0., 20., 2.]; 2];
    let far = entity(1, 90., 2., true);
    let mut filter = WorldSyncDeltaFilter::default();
    let policy = |e: &WorldSyncEntity| world_cadence(e, &observers, &[], Some(120));
    assert_eq!(policy(&far), WorldSyncCadence::Distant);
    for kind in 0..6 {
        let mut changed = far;
        match kind {
            0 => changed.flags |= WORLD_ENT_FLAG_VEH_ON_FIRE,
            1 => changed.vel = [0.; 3],
            2 => changed.model_hash += 1,
            3 => changed.heading_deg = 25.,
            4 => changed.pos[0] += 5.,
            _ => changed.vel[1] = 18.,
        }
        filter.reset();
        let start = u32::MAX - 60;
        assert!(
            filter
                .filter_delta_with_cadence(&[far], &[], 16, 16, start, policy)
                .is_some()
        );
        assert!(
            filter
                .filter_delta_with_cadence(&[changed], &[], 16, 16, start.wrapping_add(125), policy)
                .is_some()
        );
        assert_ne!(
            world_sync_list_digest(&[far]),
            world_sync_list_digest(&[changed])
        );
    }
    let ped = entity(2, -90., 1., false);
    let combat = WorldSyncPedCandidate {
        entity: ped,
        flags: WS_PED_FLAG_IN_COMBAT,
        dist_m: 90.,
        health_pct: 100,
        weapon_hash: 0,
        outfit_hash: 0,
    };
    assert_eq!(
        world_cadence(&ped, &observers, &[combat], Some(120)),
        WorldSyncCadence::Normal
    );
    assert_eq!(
        world_cadence(&far, &observers, &[], Some(150)),
        WorldSyncCadence::Normal
    );
    assert_eq!(
        world_cadence(&far, &[[30., 20., 2.]], &[], Some(40)),
        WorldSyncCadence::Normal
    );
    filter.reset();
    let parked = entity(3, 80., 0., true);
    assert!(
        filter
            .filter_delta_with_cadence(&[parked], &[], 16, 16, 0, policy)
            .is_some()
    );
    assert!(
        filter
            .filter_delta_with_cadence(&[parked], &[], 16, 16, 600, policy)
            .is_none()
    );
    let mut rolling = parked;
    rolling.vel[1] = 0.15;
    for (time, car) in [(620, rolling), (720, parked)] {
        assert!(
            filter
                .filter_delta_with_cadence(&[car], &[], 16, 16, time, policy)
                .is_some()
        );
    }
    let mut moved = ped;
    moved.pos[0] += 0.036;
    let mut before = ped;
    before.pos[0] -= 0.036;
    assert_ne!(
        world_sync_list_digest(&[before]),
        world_sync_list_digest(&[moved])
    );
    filter.reset(); // new peer
    assert!(
        filter
            .filter_delta_with_cadence(&[parked], &[], 16, 16, 810, policy)
            .is_some()
    );
    assert!(
        filter
            .filter_delta_with_cadence(&[], &[], 16, 16, 910, policy)
            .is_some()
    );
    assert!(
        filter
            .filter_delta_with_cadence(&[], &[], 16, 16, 1010, policy)
            .is_none()
    );
}
