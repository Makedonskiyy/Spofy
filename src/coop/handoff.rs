//! Negotiated seat exchange. Only the game thread may move occupants.
//! One outstanding transaction per player, scoped to the current vehicle lease.
use super::*;
use menyoo_mp_proto::{DriverHandoff as Ticket, DriverStep as Step};

const OFFER_MS: u64 = 15_000;
const COMMIT_MS: u64 = 4_000;
static NEXT_TOKEN: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Offered,
    Invited,
    Accepted,
    Give,
    Granted,
    Take,
    Restore,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Pending {
    h: Ticket,
    phase: Phase,
    expires: u64,
    vehicle: u64,
    ped: u64,
}

impl Pending {
    fn transition(self, h: Ticket, step: Step, now: u64) -> Option<Self> {
        if self.h != h || now >= self.expires {
            return Some(self);
        }
        let phase = match (self.phase, step) {
            (Phase::Offered, Step::Accept) => Phase::Give,
            (Phase::Accepted, Step::Grant) => Phase::Take,
            (Phase::Granted, Step::Done) => return None,
            (Phase::Granted, Step::Abort) => Phase::Restore,
            (Phase::Restore, Step::Abort) => return Some(self),
            (_, Step::Abort) => return None,
            _ => return Some(self),
        };
        Some(Self {
            phase,
            expires: now + COMMIT_MS,
            ..self
        })
    }

    fn blocks(self, id: u32, seat: i8, host: u32, now: u64) -> bool {
        if now >= self.expires {
            return false;
        }
        match self.phase {
            Phase::Accepted | Phase::Take => {
                id == self.h.driver && seat > 0 && host == self.h.passenger
            }
            Phase::Granted | Phase::Restore => {
                id == self.h.passenger && seat > 0 && host == self.h.driver
            }
            _ => false,
        }
    }
}

/// Ignore pre-swap poses which arrive just after the control messages.
#[derive(Clone, Copy)]
pub(super) struct Recent {
    old: u32,
    new: u32,
    until: u64,
}

fn switched(rt: &mut CoopRuntime, old: u32, new: u32, now: u64) {
    rt.recent_swap = Some(Recent {
        old,
        new,
        until: now + 500,
    });
    for p in &mut rt.peers {
        if p.ride_host_peer_id == old && p.peer_id != new && p.seat_idx > 0 {
            p.ride_host_peer_id = new;
        }
    }
}

pub(super) fn hold_state(rt: &CoopRuntime, id: u32, seat: i8, host: u32, now: u64) -> bool {
    rt.handoff.is_some_and(|p| p.blocks(id, seat, host, now))
        || rt.recent_swap.is_some_and(|s| {
            now < s.until
                && ((id == s.old && seat == 0) || (seat > 0 && host == s.old && id == s.new))
        })
}

fn notify(ru: &str, en: &str) {
    push_async_toast(
        "Online".into(),
        if crate::i18n::active_language().starts_with("ru") {
            ru
        } else {
            en
        }
        .into(),
    );
}

fn send(rt: &mut CoopRuntime, h: Ticket, step: Step, now: u64) {
    if !h.valid_sender(step, rt.local_peer_id) {
        return;
    }
    let encoded = CoopEvent {
        peer_id: rt.local_peer_id,
        kind: CoopEventKind::DriverHandoff(h, step),
    }
    .encode();
    let _ = send_raw_to_all_locked(rt, &encoded);
    if rt.pending_reliable_events.len() < 24 {
        rt.pending_reliable_events.push(PendingReliableEvent {
            encoded,
            retransmits_left: 5,
            next_tx_ms: now + 80,
        });
    }
}

fn other(rt: &CoopRuntime, id: u32) -> Option<&RemotePeer> {
    if rt.mode == COOP_MODE_OFF
        || rt.local_is_dead
        || !rt.local_in_vehicle
        || rt.local_health_pct == 0
    {
        return None;
    }
    rt.peers.iter().find(|p| {
        p.peer_id == id
            && p.in_vehicle
            && p.spawned_ped_ptr > 0x10000
            && p.health_pct > 0
            && p.action_flags & ACT_DEAD == 0
            && p.last_rx.elapsed().as_millis() < 2000
    })
}

fn offer(rt: &CoopRuntime, id: u32, token: u64, now: u64) -> Option<Pending> {
    let p = other(rt, id)?;
    let (ptr, vehicle, epoch) = rt.local_claimed_veh?;
    let h = Ticket {
        driver: rt.local_peer_id,
        passenger: id,
        vehicle,
        epoch,
        token,
        seat: p.seat_idx,
    };
    if rt.local_seat_idx != 0
        || p.ride_host_peer_id != h.driver
        || ptr <= 0x10000
        || !h.valid_sender(Step::Offer, h.driver)
    {
        return None;
    }
    Some(Pending {
        h,
        phase: Phase::Offered,
        expires: now + OFFER_MS,
        vehicle: ptr,
        ped: p.spawned_ped_ptr,
    })
}

fn invite(rt: &CoopRuntime, h: Ticket, now: u64, allow_release: bool) -> Option<Pending> {
    if rt.local_peer_id != h.passenger
        || rt.local_seat_idx != h.seat
        || ride_along_peer_id() != h.driver
    {
        return None;
    }
    let p = other(rt, h.driver)?;
    if p.seat_idx != 0 || p.ride_host_peer_id != 0 || p.spawned_veh_ptr <= 0x10000 {
        return None;
    }
    let lease = rt
        .veh_ownership
        .iter()
        .find(|r| r.veh_net_id == h.vehicle)?;
    let active = !lease.released && lease.epoch == h.epoch && lease.owner_peer_id == h.driver;
    let released = allow_release && lease.released && lease.epoch == h.epoch + 1;
    if !(active || released)
        || (lease.local_veh_ptr != 0 && lease.local_veh_ptr != p.spawned_veh_ptr)
        || (p.veh_net_id != 0 && p.veh_net_id != h.vehicle)
    {
        return None;
    }
    Some(Pending {
        h,
        phase: Phase::Invited,
        expires: now + OFFER_MS,
        vehicle: p.spawned_veh_ptr,
        ped: p.spawned_ped_ptr,
    })
}

fn still_seated(rt: &CoopRuntime, p: Pending, now: u64) -> bool {
    let current = if rt.local_peer_id == p.h.driver {
        offer(rt, p.h.passenger, p.h.token, now)
    } else {
        invite(
            rt,
            p.h,
            now,
            matches!(p.phase, Phase::Accepted | Phase::Take),
        )
    };
    current.is_some_and(|c| c.h == p.h && c.ped == p.ped && c.vehicle == p.vehicle)
}

fn available(rt: &CoopRuntime, id: u32, now: u64) -> Option<u64> {
    if let Some(p) = rt.handoff {
        return (p.phase == Phase::Invited
            && p.h.driver == id
            && p.expires > now
            && still_seated(rt, p, now))
        .then_some(p.h.token);
    }
    offer(rt, id, 1, now).map(|_| 0)
}

pub(crate) fn command(id: u32) -> Option<u64> {
    let rt = COOP_RUNTIME.try_lock().ok()?;
    available(&rt, id, coop_now_ms())
}

pub(super) static INVITED: AtomicBool = AtomicBool::new(false);

// Keep the choice tied to the exact session, seat and vehicle that the user saw.
#[derive(Clone, Debug)]
pub(crate) struct Choice {
    pending: Pending,
    pub name: String,
    pub multiple: bool,
}
impl Choice {
    pub fn incoming(&self) -> bool {
        self.pending.phase == Phase::Invited
    }
    fn id(&self) -> u32 {
        if self.incoming() {
            self.pending.h.driver
        } else {
            self.pending.h.passenger
        }
    }
    fn valid(&self, rt: &CoopRuntime, now: u64) -> bool {
        if self.incoming() {
            rt.handoff == Some(self.pending)
                && now < self.pending.expires
                && still_seated(rt, self.pending, now)
        } else {
            rt.handoff.is_none()
                && now < self.pending.expires
                && still_seated(rt, self.pending, now)
        }
    }
    pub fn current(&self) -> bool {
        is_active()
            && COOP_RUNTIME
                .try_lock()
                .map_or(true, |rt| self.valid(&rt, coop_now_ms()))
    }
}

pub(crate) fn has_invite() -> bool {
    is_active() && INVITED.load(Ordering::Acquire)
}

pub(crate) fn choose(previous: Option<&Choice>, dir: i32) -> Option<Choice> {
    if !is_active() {
        return None;
    }
    let rt = COOP_RUNTIME.try_lock().ok()?;
    let now = coop_now_ms();
    if let Some(p) = rt.handoff {
        if previous.is_some()
            || p.phase != Phase::Invited
            || now >= p.expires
            || !still_seated(&rt, p, now)
        {
            return None;
        }
        return Some(Choice {
            pending: p,
            name: other(&rt, p.h.driver)?.name.clone(),
            multiple: false,
        });
    }
    if rt.local_seat_idx != 0 || previous.is_some_and(|p| p.incoming() || !p.valid(&rt, now)) {
        return None;
    }
    let mut seats: Vec<_> = rt
        .peers
        .iter()
        .filter_map(|p| offer(&rt, p.peer_id, 1, now))
        .collect();
    seats.sort_unstable_by_key(|p| (p.h.seat, p.h.passenger));
    let idx = if let Some(prev) = previous {
        let start = seats.iter().position(|p| p.h.passenger == prev.id())?;
        (start as i32 + dir).rem_euclid(seats.len() as i32) as usize
    } else {
        0
    };
    let p = *seats.get(idx)?;
    Some(Choice {
        pending: p,
        name: other(&rt, p.h.passenger)?.name.clone(),
        multiple: seats.len() > 1,
    })
}

pub(crate) fn respond(choice: &Choice, yes: bool) -> bool {
    let Ok(mut rt) = COOP_RUNTIME.try_lock() else {
        return false;
    };
    let now = coop_now_ms();
    if !choice.valid(&rt, now) {
        return true;
    }
    if yes {
        request_locked(
            &mut rt,
            choice.id(),
            if choice.incoming() {
                choice.pending.h.token
            } else {
                0
            },
            now,
        );
    } else if choice.incoming() {
        rt.handoff = None;
        INVITED.store(false, Ordering::Release);
        crate::diagnostics::event("seat.declined");
        send(&mut rt, choice.pending.h, Step::Abort, now);
    }
    true
}

pub(crate) fn request(id: u32, token: u64) {
    let Ok(mut rt) = COOP_RUNTIME.try_lock() else {
        return;
    };
    request_locked(&mut rt, id, token, coop_now_ms());
}

fn request_locked(rt: &mut CoopRuntime, id: u32, token: u64, now: u64) {
    if available(rt, id, now) != Some(token) {
        crate::diagnostics::event("seat.stale");
        notify("Запрос устарел", "Offer no longer available");
        return;
    }
    if let Some(mut p) = rt.handoff {
        INVITED.store(false, Ordering::Release);
        p.phase = Phase::Accepted;
        p.expires = now + COMMIT_MS;
        rt.handoff = Some(p);
        crate::diagnostics::event("seat.accepted");
        send(rt, p.h, Step::Accept, now);
        notify("Ожидаем передачу управления", "Waiting for control");
    } else if let Some(p) = offer(rt, id, NEXT_TOKEN.fetch_add(1, Ordering::Relaxed), now) {
        rt.handoff = Some(p);
        crate::diagnostics::event("seat.offered");
        send(rt, p.h, Step::Offer, now);
        notify(
            "Предложение отправлено на 15 секунд",
            "Control offered for 15 seconds",
        );
    }
}

// Spectators can reuse an existing proxy after a Grant. No seating
// natives run here and a packet alone cannot transfer a local player's control.
fn observe(rt: &mut CoopRuntime, h: Ticket, now: u64) {
    let Some(lease) = rt.veh_ownership.iter().find(|r| {
        r.veh_net_id == h.vehicle
            && ((!r.released && r.epoch == h.epoch && r.owner_peer_id == h.driver)
                || (r.released && r.epoch == h.epoch + 1))
    }) else {
        return;
    };
    let Some([from, to]) = rt
        .peers
        .iter()
        .position(|p| p.peer_id == h.driver)
        .zip(rt.peers.iter().position(|p| p.peer_id == h.passenger))
        .and_then(|(a, b)| rt.peers.get_disjoint_mut([a, b]).ok())
    else {
        return;
    };
    let v = from.spawned_veh_ptr;
    if v <= 0x10000
        || v != lease.local_veh_ptr
        || !from.in_vehicle
        || from.seat_idx != 0
        || !to.in_vehicle
        || to.seat_idx != h.seat
        || to.ride_host_peer_id != h.driver
        || to.spawned_veh_ptr != 0
        || from.veh_model == 0
        || from.veh_model != to.veh_model
    {
        return;
    }
    to.spawned_veh_ptr = std::mem::take(&mut from.spawned_veh_ptr);
    to.spawned_veh_model = std::mem::take(&mut from.spawned_veh_model);
    to.seat_idx = 0;
    to.ride_host_peer_id = 0;
    to.action_flags &= !ACT_PASSENGER;
    from.seat_idx = h.seat;
    from.ride_host_peer_id = h.passenger;
    from.action_flags |= ACT_PASSENGER;
    if ride_along_peer_id() == h.driver {
        set_ride_along_peer(h.passenger);
    }
    switched(rt, h.driver, h.passenger, now);
}

pub(super) fn receive(rt: &mut CoopRuntime, h: Ticket, step: Step, now: u64) {
    if rt.local_peer_id != h.driver && rt.local_peer_id != h.passenger {
        if step == Step::Grant {
            observe(rt, h, now);
        }
        return;
    }
    if let Some(p) = rt.handoff {
        rt.handoff = p.transition(h, step, now);
        if rt.handoff.is_none() {
            INVITED.store(false, Ordering::Release);
            if step == Step::Done {
                notify("Управление передано", "Control transferred");
            } else {
                crate::diagnostics::event(if now >= p.expires { "seat.expired" } else { "seat.changed" });
        notify("Обмен отменён", "Seat swap cancelled");
            }
        }
    } else if step == Step::Offer
        && rt.last_invite != Some(h)
        && let Some(p) = invite(rt, h, now, false)
    {
        rt.handoff = Some(p);
        rt.last_invite = Some(h);
        INVITED.store(true, Ordering::Release);
    }
}

fn bind(rt: &mut CoopRuntime, p: Pending, driving: bool, now: u64) {
    let h = p.h;
    let id = if rt.local_peer_id == h.driver {
        h.passenger
    } else {
        h.driver
    };
    let Some(remote) = rt.peers.iter_mut().find(|r| r.peer_id == id) else {
        return;
    };
    remote.seat_idx = if driving { h.seat } else { 0 };
    remote.ride_host_peer_id = if driving { rt.local_peer_id } else { 0 };
    remote.spawned_veh_ptr = if driving { 0 } else { p.vehicle };
    remote.spawned_veh_model = if driving { 0 } else { remote.veh_model };
    remote.veh_net_id = if driving { 0 } else { h.vehicle };
    remote.veh_jitter.clear();
    if driving {
        remote.action_flags |= ACT_PASSENGER;
        // The ordinary driver claim below the game-thread hook increments to epoch+2.
        if let Some(rec) = rt
            .veh_ownership
            .iter_mut()
            .find(|r| r.veh_net_id == h.vehicle)
        {
            rec.local_veh_ptr = p.vehicle;
            rec.released = true;
            rec.epoch = h.epoch + 1;
            rec.owner_peer_id = 0;
            rec.updated_ms = now;
        }
    } else {
        remote.action_flags &= !ACT_PASSENGER;
    }
    if p.phase == Phase::Restore {
        switched(rt, h.passenger, h.driver, now);
    } else {
        switched(rt, h.driver, h.passenger, now);
    }
    rt.local_seat_idx = if driving { 0 } else { h.seat };
    set_ride_along_peer(if driving { 0 } else { id });
}

// Called immediately before the local seat readback and normal ownership publish.
pub(crate) fn drive(vehicle: u64, swap: impl FnOnce(u64, i8, bool) -> bool) {
    let Ok(mut rt) = COOP_RUNTIME.try_lock() else {
        return;
    };
    let Some(mut p) = rt.handoff else { return };
    let now = coop_now_ms();
    let h = p.h;
    if matches!(p.phase, Phase::Granted | Phase::Restore) {
        // A fresh claim is also proof of completion if all Done packets were lost.
        if rt
            .veh_ownership
            .iter()
            .any(|r| r.veh_net_id == h.vehicle && r.epoch > h.epoch + 1 && !r.released)
        {
            rt.handoff = None;
            return;
        }
        if p.vehicle != vehicle
            || rt.local_seat_idx != h.seat
            || ride_along_peer_id() != h.passenger
        {
            rt.handoff = None;
            return;
        }
        if p.phase == Phase::Granted && now < p.expires {
            return;
        }
        p.phase = Phase::Restore;
    } else if p.vehicle != vehicle || now >= p.expires || !still_seated(&rt, p, now) {
        rt.handoff = None;
        INVITED.store(false, Ordering::Release);
        send(&mut rt, h, Step::Abort, now);
        notify("Обмен отменён", "Seat swap cancelled");
        return;
    }
    if !matches!(p.phase, Phase::Give | Phase::Take | Phase::Restore) {
        return;
    }
    let driving = p.phase != Phase::Give;
    let id = rt.local_peer_id;
    drop(rt);
    let ok = swap(p.ped, h.seat, driving);
    let Ok(mut rt) = COOP_RUNTIME.lock() else {
        return;
    };
    if rt.local_peer_id != id || rt.handoff.map(|q| q.h) != Some(h) {
        return;
    }
    rt.handoff = None;
    if ok {
        bind(&mut rt, p, driving, now);
    }
    if !ok || p.phase == Phase::Restore {
        crate::diagnostics::event(if ok { "seat.restored" } else { "seat.swap_failed" });
        send(&mut rt, h, Step::Abort, now);
        notify(
            "Обмен отменён. Проверьте места",
            "Seat swap cancelled. Check your seats",
        );
    } else if driving {
        crate::diagnostics::event("seat.done");
        send(&mut rt, h, Step::Done, now);
        notify("Управление у вас", "You have control");
    } else {
        rt.handoff = Some(Pending {
            phase: Phase::Granted,
            expires: now + COMMIT_MS,
            ..p
        });
        crate::diagnostics::event("seat.granted");
        send(&mut rt, h, Step::Grant, now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const PTR: u64 = 0x600020000;
    const PED: u64 = 0x600010000;
    const HOST: u32 = 0x8080_0001;

    #[test]
    fn only_mutual_consent_for_the_same_lease_can_trigger_a_swap() {
        let h = Ticket {
            driver: 10,
            passenger: 20,
            vehicle: 42,
            seat: 2,
            epoch: 1,
            token: 5,
        };
        let offered = Pending {
            h,
            phase: Phase::Offered,
            expires: 1000,
            vehicle: PTR,
            ped: PED,
        };
        let invited = Pending {
            phase: Phase::Invited,
            ..offered
        };
        assert_eq!(invited.transition(h, Step::Grant, 1), Some(invited));
        assert_eq!(offered.transition(h, Step::Accept, 1000), Some(offered));
        let accepted = Pending {
            phase: Phase::Accepted,
            ..invited
        };
        for stale in [
            Ticket { epoch: 3, ..h },
            Ticket { vehicle: 43, ..h },
            Ticket { seat: 1, ..h },
            Ticket { token: 6, ..h },
            Ticket { passenger: 30, ..h },
        ] {
            assert_eq!(offered.transition(stale, Step::Accept, 2), Some(offered));
            assert_eq!(accepted.transition(stale, Step::Grant, 2), Some(accepted));
        }
        let give = offered.transition(h, Step::Accept, 10).unwrap();
        assert_eq!(give.phase, Phase::Give);
        assert_eq!(give.transition(h, Step::Accept, 11), Some(give));
        let granted = Pending {
            phase: Phase::Granted,
            ..give
        };
        assert!(granted.blocks(20, 2, 10, 12));
        assert!(!granted.blocks(20, 0, 0, 12));
        assert!(!granted.blocks(30, 2, 10, 12));
        assert!(accepted.blocks(10, 2, 20, 12));
        assert!(!accepted.blocks(10, 2, 20, 1000));
        assert_eq!(
            accepted.transition(h, Step::Grant, 12).unwrap().phase,
            Phase::Take
        );
        assert_eq!(
            granted.transition(h, Step::Abort, 13).unwrap().phase,
            Phase::Restore
        );
        assert_eq!(granted.transition(h, Step::Done, 13), None);
    }

    #[test]
    fn loopback_accept_return_and_abort_preserve_one_vehicle() {
        let _guard = crate::TEST_INPUT_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let _ = leave_lobby();
        let host = UdpSocket::bind("127.0.0.1:0").unwrap();
        host.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        join_lobby(&host.local_addr().unwrap().to_string(), "Passenger").unwrap();
        let mut buf = [0u8; 1024];
        let (_, src) = host.recv_from(&mut buf).unwrap();
        let local = LocalCoopFrame {
            pos: [100., 200., 10.],
            in_vehicle: true,
            seat_idx: 2,
            ride_host_peer_id: HOST,
            veh_model: 42,
            veh_pos: [100., 200., 10.],
            ..LocalCoopFrame::default()
        };
        let h = Ticket {
            driver: HOST,
            passenger: local_peer_id(),
            vehicle: (u64::from(HOST) << 32) | 1,
            seat: 2,
            token: 99,
            epoch: 1,
        };
        let event = |kind| {
            CoopEvent {
                peer_id: HOST,
                kind,
            }
            .encode()
        };
        let pump = || {
            std::thread::sleep(Duration::from_millis(20));
            let _ = tick_network_and_peers(&local);
        };
        let state = CoopPacket {
            kind: PKT_STATE,
            peer_id: HOST,
            seq: 1,
            flags: FLAG_IS_HOST | FLAG_IN_VEHICLE,
            name: "Pilot".into(),
            seat_idx: 0,
            ride_host_peer_id: 0,
            health_pct: 100,
            veh_model: 42,
            pos: local.pos,
            veh_pos: local.veh_pos,
            ..CoopPacket::default()
        };
        host.send_to(&state.encode(), src).unwrap();
        pump();
        set_peer_synced_state(HOST, PED, PTR, 42, 0);
        set_ride_along_peer(HOST);
        let ownership = |epoch, seat_mask, flags| {
            event(CoopEventKind::VehOwnership {
                veh_net_id: h.vehicle,
                owner_peer_id: HOST,
                epoch,
                seat_mask,
                flags,
            })
        };
        host.send_to(&ownership(1, 5, 0), src).unwrap();
        host.send_to(&event(CoopEventKind::DriverHandoff(h, Step::Offer)), src)
            .unwrap();
        pump();
        assert_eq!(command(HOST), Some(h.token));
        request(HOST, h.token + 1);
        assert_eq!(command(HOST), Some(h.token));
        let mut menu = crate::menu::MenyooState::new_in_dir(
            std::env::temp_dir().join("menyoo-driver-ui-test"),
        );
        let mut timer = crate::PressTimer::new_const();
        let sync = AtomicBool::new(true);
        // An existing input at the time of opening must be released first.
        for (open, confirm) in [(true, true), (false, true), (false, false)] {
            timer.step(
                open, false, false, false, false, confirm, false, true, &sync, &mut menu,
            );
            assert!(menu.driver_focused());
            assert_eq!(command(HOST), Some(h.token));
        }
        timer.step(
            false, false, false, false, false, false, true, true, &sync, &mut menu,
        );
        assert!(!menu.is_open && !has_invite());
        receive(
            &mut COOP_RUNTIME.lock().unwrap(),
            h,
            Step::Offer,
            coop_now_ms(),
        );
        assert_eq!(
            command(HOST),
            None,
            "repeat must not reopen a declined prompt"
        );
        let h = Ticket { token: 101, ..h };
        receive(
            &mut COOP_RUNTIME.lock().unwrap(),
            h,
            Step::Offer,
            coop_now_ms(),
        );
        assert!(has_invite());
        menu.toggle_open(false);
        assert!(menu.driver_focused());
        menu.driver_response(true, false);
        assert!(!menu.is_open && !has_invite());
        drive(PTR, |_, _, _| panic!("requires grant"));
        // Release and a passenger state can beat the Grant over UDP.
        host.send_to(&ownership(2, 0, VEH_OWN_FLAG_RELEASE), src)
            .unwrap();
        host.send_to(
            &CoopPacket {
                seq: 2,
                seat_idx: 2,
                ride_host_peer_id: h.passenger,
                ..state
            }
            .encode(),
            src,
        )
        .unwrap();
        host.send_to(&event(CoopEventKind::DriverHandoff(h, Step::Grant)), src)
            .unwrap();
        pump();
        let mut calls = 0;
        drive(PTR, |ped, seat, take| {
            assert_eq!((ped, seat, take), (PED, 2, true));
            calls += 1;
            true
        });
        assert_eq!(calls, 1);
        assert_eq!(claim_local_vehicle_ownership(PTR, 5), h.vehicle);
        assert_eq!(ride_along_peer_id(), 0);
        assert_eq!(command(HOST), Some(0));
        menu.toggle_open(true);
        assert!(menu.driver_focused());
        menu.driver_response(true, true);
        assert!(!menu.is_open);
        let reverse = {
            let rt = COOP_RUNTIME.lock().unwrap();
            assert_eq!(rt.local_claimed_veh, Some((PTR, h.vehicle, 3)));
            assert_eq!(rt.peers[0].spawned_veh_ptr, 0);
            assert!(hold_state(&rt, HOST, 0, 0, coop_now_ms()));
            rt.handoff.unwrap().h
        };
        assert_eq!(
            (
                reverse.epoch,
                reverse.driver,
                reverse.passenger,
                reverse.seat
            ),
            (3, h.passenger, HOST, 2)
        );
        let inject = |step| {
            receive(
                &mut COOP_RUNTIME.lock().unwrap(),
                reverse,
                step,
                coop_now_ms(),
            )
        };
        inject(Step::Accept);
        drive(PTR, |_, seat, take| {
            assert_eq!((seat, take), (2, false));
            true
        });
        assert_eq!(driver_for_vehicle(PTR), Some(HOST));
        release_local_vehicle_ownership(PTR);
        inject(Step::Abort);
        inject(Step::Abort);
        drive(PTR, |_, _, take| {
            assert!(take);
            true
        });
        assert_eq!(ride_along_peer_id(), 0);
        assert_eq!(claim_local_vehicle_ownership(PTR, 5), h.vehicle);
        assert_eq!(
            COOP_RUNTIME.lock().unwrap().local_claimed_veh,
            Some((PTR, h.vehicle, 5))
        );
        let third = HOST + 1;
        let third_packet = CoopPacket {
            kind: PKT_STATE,
            peer_id: third,
            seq: 1,
            flags: FLAG_IN_VEHICLE | FLAG_PASSENGER,
            name: "Copilot".into(),
            seat_idx: 1,
            ride_host_peer_id: h.passenger,
            health_pct: 100,
            veh_model: 42,
            pos: local.pos,
            veh_pos: local.veh_pos,
            ..CoopPacket::default()
        };
        host.send_to(&third_packet.encode(), src).unwrap();
        std::thread::sleep(Duration::from_millis(20));
        let _ = tick_network_and_peers(&LocalCoopFrame {
            seat_idx: 0,
            ride_host_peer_id: 0,
            ..local
        });
        set_peer_synced_state(third, PED + 0x10000, 0, 0, 0);
        let first = choose(None, 0).unwrap();
        assert!(first.multiple);
        assert_eq!(first.id(), third);
        let second = choose(Some(&first), 1).unwrap();
        assert_eq!(second.id(), HOST);
        assert_eq!(choose(Some(&second), 1).unwrap().id(), third);
        menu.toggle_open(true);
        assert!(menu.driver_focused());
        menu.toggle_open(true);
        assert!(menu.is_open && !menu.driver_focused());
        menu.close_menu();
        assert!(respond(&second, true));
        drive(PTR + 1, |_, _, _| panic!("vehicle changed"));
        assert!(COOP_RUNTIME.lock().unwrap().handoff.is_none());
        let _ = leave_lobby();
    }
}
