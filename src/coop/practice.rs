//! One real game thread, one scripted UDP guest. No discovery, room or public port.
use super::*;

static ID: AtomicU32 = AtomicU32::new(0);
static PAUSE_END: AtomicU64 = AtomicU64::new(0);
static HOST_FRAME: AtomicU64 = AtomicU64::new(0);
static ADMITTED: AtomicBool = AtomicBool::new(false);
static CHECKED: AtomicU64 = AtomicU64::new(0);
static OBSERVED: AtomicU8 = AtomicU8::new(0);

pub(super) fn reset() {
    ID.store(0, Ordering::Release);
    PAUSE_END.store(0, Ordering::Relaxed);
    HOST_FRAME.store(0, Ordering::Relaxed);
    ADMITTED.store(false, Ordering::Relaxed);
    CHECKED.store(0, Ordering::Relaxed);
    OBSERVED.store(0, Ordering::Relaxed);
}

pub(super) fn begin(id: u32) {
    reset();
    ID.store(id, Ordering::Release);
}

pub(crate) fn report_error(en: &str, ru: &str) {
    let text = if crate::i18n::active_language().starts_with("ru") {
        ru
    } else {
        en
    };
    push_async_toast("Spofy Online".into(), text.into());
    crate::diagnostics::event("solo.start_failed");
}

pub(crate) fn start(pos: [f32; 3], model: u64, car: u64) {
    if is_active() || is_connecting() || loading::visible() || embedded_relay_port().is_some() {
        report_error(
            "Leave the session and stop the local relay first",
            "Сначала выйдите из сессии и остановите локальный релей",
        );
        return;
    }
    if model == 0
        || !is_valid_world_pos(pos)
        || pos[2] < LOOPBACK_MIN_SAFE_Z
        || pos[2] > LOOPBACK_MAX_SAFE_Z
    {
        report_error("Move to an open street first", "Выйдите на открытую улицу");
        return;
    }
    if open_direct_host(0, "Solo", true).is_err() {
        report_error(
            "Cannot open a local UDP port",
            "Не удалось открыть локальный порт UDP",
        );
        return;
    }
    let generation = current_session_gen();
    if start_loopback_test_peer_ex(pos, model, car).is_err() {
        queue_despawns(leave_lobby_if_gen(generation));
        report_error(
            "Cannot start the simulated player",
            "Не удалось создать тестового игрока",
        );
        return;
    }
    crate::diagnostics::event("solo.started");
}

pub(crate) fn pause() {
    if COOP_LOOPBACK_ON.load(Ordering::Acquire)
        && coop_now_ms() >= PAUSE_END.load(Ordering::Relaxed)
    {
        PAUSE_END.store(coop_now_ms() + 4000, Ordering::Release);
        crate::diagnostics::event("solo.pause");
    }
}

pub(crate) fn should_check(id: u32) -> bool {
    id != 0
        && ID.load(Ordering::Acquire) == id
        && coop_now_ms().saturating_sub(CHECKED.load(Ordering::Relaxed)) >= 200
}

pub(crate) fn observe(id: u32, actor: bool, vehicle: bool, driving: bool) {
    if !should_check(id) {
        return;
    }
    let status = if !actor {
        1
    } else if !vehicle {
        2
    } else if driving {
        3
    } else {
        4
    };
    CHECKED.store(coop_now_ms(), Ordering::Relaxed);
    if OBSERVED.swap(status, Ordering::Relaxed) != status {
        crate::diagnostics::event(match status {
            1 => "game.solo_actor_pending",
            2 => "game.solo_seat_pending",
            3 => "game.solo_driver",
            _ => "game.solo_on_foot",
        });
    }
}

pub(crate) fn status() -> String {
    let now = coop_now_ms();
    let (en, ru) = if now < PAUSE_END.load(Ordering::Acquire) {
        ("Paused", "Пауза")
    } else if now.saturating_sub(HOST_FRAME.load(Ordering::Relaxed)) > 1500 {
        ("No reply", "Нет ответа")
    } else if now.saturating_sub(CHECKED.load(Ordering::Relaxed)) > 1500 {
        ("Waiting for game", "Ждём игру")
    } else {
        match OBSERVED.load(Ordering::Relaxed) {
            1 => ("Waiting for player", "Ждём игрока"),
            2 => ("Checking seat", "Проверка места"),
            _ if !ADMITTED.load(Ordering::Relaxed) => ("Confirming", "Подтверждение"),
            3 => ("Driving", "За рулём"),
            _ => ("On foot", "Пешком"),
        }
    };
    if crate::i18n::active_language().starts_with("ru") {
        ru.into()
    } else {
        en.into()
    }
}

pub(super) struct Feedback {
    host: u32,
    guest: u32,
    ticket: u32,
    paused: bool,
    last_seq: Option<u16>,
}

impl Feedback {
    pub(super) fn new(host: u32, guest: u32) -> Self {
        Self {
            host,
            guest,
            ticket: ready::new_ticket(false),
            paused: false,
            last_seq: None,
        }
    }

    pub(super) fn paused(&mut self) -> bool {
        if coop_now_ms() < PAUSE_END.load(Ordering::Acquire) {
            self.paused = true;
            return true;
        }
        if self.paused {
            self.paused = false;
            self.ticket = ready::new_ticket(false);
            ADMITTED.store(false, Ordering::Relaxed);
            crate::diagnostics::event("solo.resumed");
        }
        false
    }

    pub(super) fn receive(&mut self, sock: &UdpSocket, target: SocketAddr) {
        let mut buf = [0u8; 2048];
        for _ in 0..32 {
            let Ok((n, src)) = sock.recv_from(&mut buf) else {
                break;
            };
            if src != target {
                continue;
            }
            let raw = &buf[..n];
            let ready::Message::Host(echo) = ready::read(raw, self.guest) else {
                continue;
            };
            let Some(frame) = CoopPacket::decode(raw) else {
                continue;
            };
            if frame.peer_id != self.host
                || !is_valid_world_pos(frame.pos)
                || self
                    .last_seq
                    .is_some_and(|seq| (frame.seq.wrapping_sub(seq) as i16) <= 0)
            {
                continue;
            }
            self.last_seq = Some(frame.seq);
            HOST_FRAME.store(coop_now_ms(), Ordering::Relaxed);
            if echo == self.ticket && !ADMITTED.swap(true, Ordering::Relaxed) {
                crate::diagnostics::event("solo.confirmed");
            }
        }
    }

    pub(super) fn state(&self, core: &[u8; COOP_PACKET_SIZE]) -> ready::State {
        if HOST_FRAME.load(Ordering::Relaxed) == 0 {
            return ready::State::joining(core, false);
        }
        let ticket = if ADMITTED.load(Ordering::Relaxed) {
            0
        } else {
            self.ticket
        };
        ready::State::guest(core, self.host, ticket)
    }
}
