//! Guest admission and a bounded, loss-tolerant proximity snapshot.
use super::*;

// Keep the 160-byte core intact, including all three extended action bits.
#[cfg(test)]
pub(super) fn host_state(
    core: &[u8; COOP_PACKET_SIZE],
    traffic: bool,
) -> [u8; COOP_PACKET_SIZE + 4] {
    let mut raw = [0; COOP_PACKET_SIZE + 4];
    raw[..COOP_PACKET_SIZE].copy_from_slice(core);
    raw[COOP_PACKET_SIZE..].copy_from_slice(&[b'S', b'P', 1, u8::from(traffic)]);
    raw
}

pub(super) fn traffic(raw: &[u8]) -> Option<bool> {
    if raw.get(5) != Some(&PKT_STATE) {
        return None;
    }
    match raw.get(COOP_PACKET_SIZE..)? {
        [b'S', b'P', 1, flag @ 0..=1] => Some(*flag != 0),
        [
            b'S',
            b'P',
            3,
            flag @ 0..=1,
            _,
            _,
            _,
            _,
            _,
            _,
            _,
            _,
            tail @ ..,
        ]
        | [b'S', b'P', 2, flag @ 0..=1, tail @ ..]
            if tail.len() % 8 == 0 && tail.len() <= 8 * usize::from(MAX_LOBBY_PLAYERS) =>
        {
            Some(*flag != 0)
        }
        _ => None,
    }
}

const MAX_CHUNKS: usize = WORLD_SYNC_MAX_TOTAL.div_ceil(WORLD_SYNC_MAX_PER_PACKET);
const _: () = assert!(MAX_CHUNKS <= 8 && 12 + WORLD_SYNC_MAX_PER_PACKET * 33 + 8 <= 1160);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Chunk {
    seq: u32,
    part: u8,
    count: u8,
}

impl Chunk {
    pub(super) fn read(raw: &[u8]) -> Option<Self> {
        if raw.len() < 20 || raw[5] != PKT_WORLD_SYNC {
            return None;
        }
        let n = usize::from(raw[6]) + usize::from(raw[7]);
        if n > WORLD_SYNC_MAX_PER_PACKET || raw.len() != 20 + 33 * n {
            return None;
        }
        let tail = &raw[raw.len() - 8..];
        if &tail[..2] != b"SP" || tail[6] >= tail[7] || tail[7] as usize > MAX_CHUNKS {
            return None;
        }
        Some(Self {
            seq: u32::from_le_bytes(tail[2..6].try_into().ok()?),
            part: tail[6],
            count: tail[7],
        })
    }
}

/// Keep zero flag bytes explicit so older readers never mistake a trailer for flags.
pub(super) fn label(raw: &mut Vec<u8>, seq: u32, part: usize, count: usize) {
    raw.resize(12 + (usize::from(raw[6]) + usize::from(raw[7])) * 33, 0);
    raw.extend_from_slice(b"SP");
    raw.extend_from_slice(&seq.to_le_bytes());
    raw.extend_from_slice(&[part as u8, count as u8]);
}

#[derive(Default)]
pub(super) struct Baseline {
    seq: Option<u32>,
    count: u8,
    seen: u8,
}
impl Baseline {
    pub(super) fn progress(&self) -> (u32, u8) {
        (self.seen.count_ones(), self.count)
    }
    pub(super) const EMPTY: Self = Self {
        seq: None,
        count: 0,
        seen: 0,
    };
    pub(super) fn accept(&mut self, c: Chunk) -> bool {
        if self
            .seq
            .is_none_or(|old| (c.seq.wrapping_sub(old) as i32) > 0)
        {
            self.seq = Some(c.seq);
            self.count = c.count;
            self.seen = 0;
        }
        if self.seq != Some(c.seq) || self.count != c.count || self.seen & (1 << c.part) != 0 {
            return false;
        }
        self.seen |= 1 << c.part;
        true
    }
    fn complete(&self) -> bool {
        self.count > 0 && self.seen.count_ones() == u32::from(self.count)
    }
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub(crate) enum Stage {
    Connect,
    Host,
    Engine,
    Position,
    Streaming,
    Characters,
    Vehicles,
    Confirm,
    Traffic,
    Apply,
    Ready,
}
#[derive(Clone, Debug, Hash)]
pub(crate) struct View {
    pub stage: Stage,
    pub percent: u8,
    pub seconds: Option<u64>,
    pub name: String,
    pub players: usize,
    pub max: u8,
    pub ping: Option<u32>,
}

#[derive(Default)]
pub(super) struct JoinMove {
    requested: Option<u64>,
}

#[derive(Debug, PartialEq)]
pub(super) enum Move {
    Wait,
    Request([f32; 3]),
    Reached,
}

impl JoinMove {
    pub(super) const EMPTY: Self = Self { requested: None };
    // Movement requests can be discarded by the engine during streaming.
    // Only a subsequent local frame acknowledges arrival. Never chase a
    // moving host once inside the streaming radius after a request.
    pub(super) fn step(&mut self, now: u64, pos: [f32; 3], host: [f32; 3]) -> Move {
        if !is_valid_world_pos(pos) || !is_valid_world_pos(host) {
            return Move::Wait;
        }
        let d = dist3(pos, host);
        if d <= 8. || (self.requested.is_some() && d <= WORLD_SYNC_PROXIMITY_M) {
            return Move::Reached;
        }
        if host[0].hypot(host[1]) <= 10.
            || self.requested.is_some_and(|t| now.saturating_sub(t) < 2000)
        {
            return Move::Wait;
        }
        self.requested = Some(now);
        Move::Request([host[0] + 2.5, host[1], host[2] + 0.3])
    }
}

struct Join {
    restore_env: bool,
    traffic_progress: Option<u8>,
    stage_since: Instant,
    echoed: bool,
    blocked: bool,
    nonce: u32,
    v2: bool,
    host_id: u32,
    incompatible: bool,
    require_host_entity: bool,
    started: Instant,
    generation: Option<u64>,
    stage: Stage,
    percent: u8,
    ready_at: Option<Instant>,
    first_progress: Option<Instant>,
    applying: Option<Instant>,
}
static JOIN: Mutex<Option<Join>> = Mutex::new(None);
static VISIBLE: AtomicBool = AtomicBool::new(false);
static CANCEL: AtomicBool = AtomicBool::new(false);
pub(crate) fn visible() -> bool {
    VISIBLE.load(Ordering::Acquire)
}
pub(super) fn check() -> Result<(), String> {
    if CANCEL.load(Ordering::Acquire) {
        Err("Join cancelled".into())
    } else {
        Ok(())
    }
}

pub(super) fn disconnected() {
    if visible() {
        let mut lock = JOIN.lock().unwrap();
        if lock.as_ref().is_some_and(|j| j.generation.is_some()) {
            *lock = None;
            VISIBLE.store(false, Ordering::Release);
        }
    }
}

pub(super) fn notify(title: String, body: String) {
    // Successful transport negotiation is still too early to announce entry.
    if check().is_ok()
        && !JOIN
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|j| j.generation.is_some())
    {
        push_async_toast(title, body);
    }
}
pub(super) fn spawn(work: impl FnOnce() + Send + 'static) {
    CANCEL.store(false, Ordering::Release);
    *JOIN.lock().unwrap() = Some(Join {
        restore_env: false,
        traffic_progress: None,
        stage_since: Instant::now(),
        echoed: false,
        blocked: false,
        nonce: 0,
        v2: false,
        host_id: 0,
        incompatible: false,
        require_host_entity: false,
        started: Instant::now(),
        generation: None,
        stage: Stage::Connect,
        percent: 0,
        ready_at: None,
        first_progress: None,
        applying: None,
    });
    VISIBLE.store(true, Ordering::Release);
    std::thread::spawn(move || {
        work();
        let mut lock = JOIN.lock().unwrap();
        if let Some(join) = lock.as_mut() {
            if join.generation.is_none() {
                *lock = None;
                VISIBLE.store(false, Ordering::Release);
            }
        }
        CANCEL.store(false, Ordering::Release);
        COOP_CONNECTING.store(false, Ordering::Release);
    });
}

/// Called at publication, never infer success from the presence of an old session.
pub(super) fn published() -> Result<(), String> {
    let generation = current_session_gen();
    let mut lock = JOIN.lock().unwrap();
    if CANCEL.load(Ordering::Acquire) {
        drop(lock);
        queue_despawns(leave_lobby_if_gen(generation));
        return Err("Join cancelled".into());
    }
    if let Some(j) = lock.as_mut() {
        j.generation = Some(generation);
        j.phase(Stage::Host, 25);
        j.first_progress = Some(Instant::now());
    }
    Ok(())
}

pub(crate) fn view() -> Option<View> {
    if !visible() {
        return None;
    }
    let lock = JOIN.lock().unwrap();
    let j = lock.as_ref()?;
    let elapsed = j.first_progress.map_or(0, |t| t.elapsed().as_secs());
    let seconds = if j.percent > 25 && j.percent < 100 && elapsed > 0 {
        Some((elapsed * (100 - j.percent) as u64).div_ceil((j.percent - 25) as u64))
    } else {
        None
    };
    let active = j.generation.is_some();
    let ping = COOP_RTT_MS.load(Ordering::Relaxed);
    Some(View {
        stage: j.stage,
        percent: j.percent,
        seconds,
        name: if active {
            COOP_SESSION_LOBBY_NAME
                .try_lock()
                .map(|n| n.clone())
                .unwrap_or_default()
        } else {
            String::new()
        },
        players: if active {
            1 + COOP_PEER_COUNT.load(Ordering::Acquire) as usize
        } else {
            0
        },
        max: if active {
            COOP_SESSION_MAX_PLAYERS.load(Ordering::Acquire)
        } else {
            0
        },
        ping: (active && ping != u32::MAX).then_some(ping),
    })
}

impl Join {
    fn phase(&mut self, stage: Stage, percent: u8) {
        if stage != self.stage {
            self.stage_since = Instant::now();
            self.stage = stage;
            crate::diagnostics::event(match stage {
                Stage::Connect => "net.join_connect",
                Stage::Host => "net.join_host",
                Stage::Engine => "net.join_local_player",
                Stage::Position => "net.join_position",
                Stage::Streaming => "net.join_streaming",
                Stage::Characters => "net.join_character",
                Stage::Vehicles => "net.join_vehicle",
                Stage::Traffic => "net.join_traffic",
                Stage::Apply => "net.join_apply",
                Stage::Confirm => "net.join_confirm",
                Stage::Ready => "net.world_applied",
            });
        }
        self.percent = percent;
    }

    fn invalidate(&mut self, stage: Stage, percent: u8) {
        self.nonce = 0;
        self.echoed = false;
        self.applying = None;
        self.phase(stage, percent);
    }

    fn expired(&self) -> bool {
        let budget = match self.stage {
            Stage::Connect | Stage::Host | Stage::Position => 35,
            Stage::Engine | Stage::Streaming => 75,
            Stage::Characters | Stage::Vehicles | Stage::Confirm => 25,
            Stage::Traffic | Stage::Apply => 12,
            Stage::Ready => return false,
        };
        self.stage_since.elapsed() >= Duration::from_secs(budget)
            || self.started.elapsed() >= Duration::from_secs(150)
    }
}

// Also called by the UDP worker. Never wait for the UI or touch engine memory there.
pub(crate) fn waiting_for_engine() {
    if visible()
        && let Ok(mut lock) = JOIN.try_lock()
        && let Some(j) = lock.as_mut()
        && j.generation == Some(current_session_gen())
        && j.ready_at.is_none()
    {
        j.restore_env = true;
        j.invalidate(Stage::Engine, 30);
    }
}

pub(super) fn incompatible() {
    if let Some(j) = JOIN.lock().unwrap().as_mut()
        && j.generation == Some(current_session_gen())
        && !j.incompatible
    {
        crate::diagnostics::event("net.join_version_mismatch");
        j.incompatible = true;
        j.invalidate(Stage::Host, 25);
    }
}

// Keep the request and its phase from the same engine frame. Only completion
// may send Guest after an echo. Streaming and lost actors revoke the ticket.
pub(super) fn outgoing(host: u32, paused: bool) -> ready::Message {
    if !visible() {
        return ready::Message::Guest;
    }
    let lock = JOIN.lock().unwrap();
    let Some(j) = lock.as_ref() else {
        return ready::Message::Guest;
    };
    if paused || j.generation != Some(current_session_gen()) || j.host_id != host {
        return ready::Message::Joining;
    }
    match j.stage {
        Stage::Confirm if j.nonce != 0 => ready::Message::Request(j.nonce),
        Stage::Traffic => ready::Message::Snapshot,
        Stage::Ready => ready::Message::Guest,
        _ => ready::Message::Joining,
    }
}

#[cfg(test)]
fn ticket(host: u32) -> Option<u32> {
    match outgoing(host, false) {
        ready::Message::Request(nonce) => Some(nonce),
        _ => None,
    }
}

// Observe transport state first. Only the matching game frame may advance admission.
pub(super) fn observe(
    rt: &CoopRuntime,
    pos: [f32; 3],
    streaming: bool,
    actions: &mut CoopTickActions,
) {
    if !visible() || rt.mode == COOP_MODE_OFF {
        return;
    }
    let mut lock = JOIN.lock().unwrap();
    let Some(j) = lock.as_mut() else { return };
    if j.generation != Some(current_session_gen()) || j.ready_at.is_some() {
        return;
    }

    let host_id = if rt.mode == COOP_MODE_CLIENT && !rt.is_dedicated_server {
        rt.host_peer_id
    } else {
        0
    };
    if j.incompatible {
        return;
    }
    if j.host_id != host_id {
        j.host_id = host_id;
        j.v2 = false;
        j.invalidate(Stage::Host, 25);
    }
    let paused = streaming || actions.cutscene_paused || actions.auto_teleport_pos.is_some();
    j.require_host_entity = false;
    j.traffic_progress = None;
    if rt.mode == COOP_MODE_HOST {
        if !rt.peers.iter().any(|p| p.has_valid_pose) {
            j.invalidate(Stage::Host, 25);
            return;
        }
    } else if !rt.is_dedicated_server {
        // The game can reset time and weather while loading a different cell.
        // Consume host deltas on the wire, then reapply the latest values once.
        if paused || rt.pending_auto_tp_to_host {
            actions.sync_clock = None;
            actions.sync_weather = None;
            actions.world_env_sync = None;
            j.restore_env = true;
        }
        let now = coop_now_ms();
        let Some(host) = rt.peers.iter().find(|p| {
            rt.host_state_seen && p.peer_id == host_id && p.has_valid_pose && p.arrival.fresh(now)
        }) else {
            j.invalidate(Stage::Host, 25);
            return;
        };
        j.v2 |= host.arrival.capable;
        j.echoed = host.arrival.acknowledged(j.nonce, now);
        let hp = if host.in_vehicle {
            host.last_veh_pos
        } else {
            host.last_pos
        };
        if rt.pending_auto_tp_to_host || !is_valid_world_pos(hp) {
            j.invalidate(Stage::Position, 45);
            return;
        }
        if j.restore_env && !paused && is_valid_world_pos(pos) && effective_sync_world() {
            let (h, m) = rt.last_world_sync_hour_min;
            if h < 24 && m < 60 {
                actions.sync_clock = Some((i32::from(h), i32::from(m)));
            }
            if rt.last_world_sync_weather >= 0 {
                actions.sync_weather = Some(rt.last_world_sync_weather);
            }
            if let Some(mut env) = rt.last_world_env_state {
                if h < 24 && m < 60 {
                    env.hour = h;
                    env.minute = m;
                }
                if let Some(weather) = actions.sync_weather {
                    env.weather_id = weather;
                }
                actions.world_env_sync = Some(env);
            }
            j.restore_env = false;
        }
        let distance = dist3(hp, pos);
        let nearby = should_spawn_peer_in_bubble(distance, false);
        if !nearby && COOP_AUTO_TP_HOST.load(Ordering::Relaxed) {
            j.invalidate(Stage::Position, 45);
            return;
        }
        j.require_host_entity = nearby;
        if j.nonce != 0 && ready::distant_join(j.nonce) == nearby {
            j.invalidate(Stage::Characters, 65);
        }
        if distance <= WORLD_SYNC_PROXIMITY_M
            && rt.host_traffic == Some(true)
            && !rt.baseline.complete()
        {
            j.traffic_progress =
                Some(75 + (15 * rt.baseline.seen.count_ones() as u8) / rt.baseline.count.max(1));
        }
    }
    j.blocked = paused || !is_valid_world_pos(pos);
    if j.blocked {
        j.invalidate(Stage::Streaming, 55);
    } else if matches!(j.stage, Stage::Host | Stage::Engine | Stage::Position) {
        j.phase(Stage::Characters, 65);
    }
}

pub(crate) fn applied(
    generation: u64,
    pending_models: bool,
    host_live: bool,
    vehicle_ready: bool,
    streaming: bool,
) {
    if !visible() {
        return;
    }
    let mut lock = JOIN.lock().unwrap();
    let Some(j) = lock.as_mut() else { return };
    if j.generation != Some(generation)
        || generation != current_session_gen()
        || matches!(
            j.stage,
            Stage::Connect | Stage::Host | Stage::Engine | Stage::Position | Stage::Ready
        )
    {
        return;
    }
    if streaming || j.blocked {
        j.invalidate(Stage::Streaming, 55);
        return;
    }
    if j.require_host_entity && !host_live {
        j.invalidate(Stage::Characters, 65);
        return;
    }
    if j.require_host_entity && !vehicle_ready {
        j.invalidate(Stage::Vehicles, 72);
        return;
    }
    // A missing cosmetic or ambient delta must never eject a connected guest.
    if j.nonce == 0 {
        if let Some(percent) = j.traffic_progress {
            j.phase(Stage::Traffic, percent);
            return;
        }
        if pending_models
            && j.applying.get_or_insert_with(Instant::now).elapsed() < Duration::from_secs(3)
        {
            j.phase(Stage::Apply, 92);
            return;
        }
        if j.v2 {
            j.nonce = ready::new_ticket(!j.require_host_entity);
            j.phase(Stage::Confirm, 96);
            return;
        }
        crate::diagnostics::event("net.join_local_confirmation_only");
    }
    if j.v2 && !j.echoed {
        return;
    }
    j.phase(Stage::Ready, 100);
    j.ready_at = Some(Instant::now());
}

pub(crate) fn cancel() {
    end(None);
}
fn end(error: Option<(&str, &str)>) {
    let session = {
        let mut lock = JOIN.lock().unwrap();
        let Some(j) = lock.take() else { return };
        if COOP_CONNECTING.load(Ordering::Acquire) {
            CANCEL.store(true, Ordering::Release);
        }
        VISIBLE.store(false, Ordering::Release);
        j.generation
    };
    if let Some(g) = session {
        queue_despawns(leave_lobby_if_gen(g));
    }
    if let Some((en, ru)) = error {
        let msg = if crate::i18n::active_language().starts_with("ru") {
            ru
        } else {
            en
        }
        .to_owned();
        set_conn_error(Some(msg.clone()));
        push_async_toast("Spofy Online".into(), msg);
    }
}

/// Return true once to close the underlying menu after a successful join.
pub(crate) fn poll() -> bool {
    if !visible() {
        return false;
    }
    let mut lock = JOIN.lock().unwrap();
    let Some(j) = lock.as_ref() else { return false };
    if j.generation
        .is_some_and(|g| g != current_session_gen() || !is_active())
    {
        *lock = None;
        VISIBLE.store(false, Ordering::Release);
        return false;
    }
    if j.incompatible {
        drop(lock);
        end(Some((
            "Different Spofy versions. Install the same build.",
            "Версии Spofy различаются. Установите одну сборку.",
        )));
        return false;
    }
    if j.ready_at
        .is_some_and(|t| t.elapsed() >= Duration::from_millis(220))
    {
        *lock = None;
        VISIBLE.store(false, Ordering::Release);
        return true;
    }
    if j.generation.is_some()
        && j.ready_at.is_none()
        && COOP_MODE.load(Ordering::Acquire) == COOP_MODE_HOST
        && COOP_PEER_COUNT.load(Ordering::Acquire) == 0
    {
        drop(lock);
        crate::diagnostics::event("net.join_host_left");
        end(Some((
            "Host left during join. Ask for a new code.",
            "Хост вышел при входе. Запросите новый код.",
        )));
    } else if j.expired() {
        let stage = j.stage;
        drop(lock);
        let (code, en, ru) = match stage {
            Stage::Engine => (
                "game.join_engine_timeout",
                "Local character unavailable",
                "Игра не загрузила вашего персонажа",
            ),
            Stage::Streaming => (
                "game.join_stream_timeout",
                "Area still loading",
                "Локация не загрузилась",
            ),
            Stage::Characters => (
                "game.join_character_timeout",
                "Host character missing",
                "Персонаж хоста не появился",
            ),
            Stage::Vehicles => (
                "game.join_vehicle_timeout",
                "Host vehicle or seat not confirmed",
                "Не подтверждены транспорт или место хоста",
            ),
            Stage::Confirm => (
                "net.join_confirm_timeout",
                "Host did not confirm your character",
                "Хост не подтвердил появление игрока",
            ),
            Stage::Connect => (
                "net.join_relay_timeout",
                "Relay did not answer",
                "Релей не ответил",
            ),
            Stage::Host => (
                "net.join_host_timeout",
                "No game data from host",
                "Нет игровых данных от хоста",
            ),
            Stage::Position => (
                "game.join_position_timeout",
                "Failed to reach host",
                "Не удалось переместиться к хосту",
            ),
            Stage::Traffic => (
                "net.join_traffic_timeout",
                "Incomplete traffic snapshot",
                "Не все данные трафика получены",
            ),
            Stage::Apply | Stage::Ready => (
                "game.join_apply_timeout",
                "World could not be applied",
                "Не удалось применить данные мира",
            ),
        };
        crate::diagnostics::event(code);
        let (source, label) = match stage {
            Stage::Connect | Stage::Host | Stage::Traffic | Stage::Confirm => ("Network", "Сеть"),
            _ => ("Game", "Игра"),
        };
        end(Some((
            &format!("{source} — {en}"),
            &format!("{label} — {ru}"),
        )));
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn join_retries_only_until_local_position_confirms_arrival() {
        let mut m = JoinMove::default();
        let host = [500., 200., 5.];
        let far = [20., 30., 5.];
        assert_eq!(m.step(1, [0.; 3], host), Move::Wait);
        assert!(matches!(m.step(2, far, host), Move::Request(_)));
        assert_eq!(m.step(5, far, host), Move::Wait);
        assert!(matches!(m.step(2002, far, host), Move::Request(_)));
        assert_eq!(m.step(2010, [504., 200., 5.], host), Move::Reached);
    }

    #[test]
    fn nearby_storefront_deltas_merge_without_duplicating_doors() {
        let d = |door_key, open_ratio_q8| SyncedDoorEntry {
            door_key,
            pos: [25., 45., 1.],
            model_hash: 9,
            is_locked: false,
            open_ratio_q8,
        };
        let mut doors = Vec::new();
        merge_doors(&mut doors, &[d(1, 128), d(2, 128)]);
        merge_doors(&mut doors, &[d(1, 255)]);
        assert_eq!(doors, vec![d(2, 128), d(1, 255)]);
        for id in 3..100 {
            merge_doors(&mut doors, &[d(id, 128)]);
        }
        assert_eq!(doors.len(), STORY_MISSION_MAX_DOORS);
        assert_eq!(doors.last().unwrap().door_key, 99);
    }

    #[test]
    fn cancel_during_handshake_never_publishes_a_guest() {
        let _guard = crate::TEST_INPUT_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let _ = leave_lobby();
        let (go, wait) = std::sync::mpsc::channel();
        COOP_CONNECTING.store(true, Ordering::Release);
        spawn(move || {
            wait.recv().unwrap();
            assert!(check().is_err());
        });
        assert!(visible());
        cancel();
        go.send(()).unwrap();
        let t = Instant::now();
        while is_connecting() && t.elapsed() < Duration::from_secs(2) {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!visible() && !is_connecting() && !is_active());
    }

    #[test]
    fn discovery_rejects_unmarked_lan_and_public_rooms() {
        let mut lan = encode_lan_beacon(42, 12345, 1, "Player", None);
        assert!(decode_lan_beacon(&lan, Ipv4Addr::LOCALHOST.into()).is_some());
        lan[..4].copy_from_slice(b"MYCB");
        assert!(decode_lan_beacon(&lan, Ipv4Addr::LOCALHOST.into()).is_none());
        for name in ["Other", "Night SP1/City", "SP2/Private"] {
            assert!(
                PublicLobbyEntry {
                    name: name.into(),
                    ..Default::default()
                }
                .spofy_only()
                .is_none()
            );
        }
        assert_eq!(
            PublicLobbyEntry {
                name: "SP1/Москва".into(),
                ..Default::default()
            }
            .spofy_only()
            .unwrap()
            .name,
            "Москва"
        );
    }

    #[test]
    fn reordered_snapshot_parts_survive_loss_and_reject_stale_replays() {
        let mut baseline = Baseline::EMPTY;
        let vehicles: Vec<_> = (1..=35)
            .map(|id| WorldSyncEntity {
                net_id: id,
                is_veh: true,
                model_hash: 3,
                pos: [400., 80., 5.],
                flags: 1,
                ..Default::default()
            })
            .collect();
        let mut chunks = encode_world_sync_chunks(12, &vehicles, &[]);
        assert_eq!(chunks.len(), 2);
        for (i, raw) in chunks.iter_mut().enumerate() {
            label(raw, u32::MAX, i, 2);
            assert!(raw.len() <= 1160);
            let Some(MycpPacket::WorldSync(p)) = MycpPacket::decode(raw) else {
                panic!()
            };
            assert!(p.entities.iter().all(|e| e.flags == 1));
        }
        let first = Chunk::read(&chunks[0]).unwrap();
        let last = Chunk::read(&chunks[1]).unwrap();
        assert!(baseline.accept(last));
        assert!(!baseline.accept(last));
        assert!(!baseline.complete());
        assert!(baseline.accept(first));
        assert!(baseline.complete());
        assert!(baseline.accept(Chunk { seq: 0, ..first }));
        assert!(!baseline.accept(last));
        assert!(!baseline.complete());
        assert!(baseline.accept(Chunk { seq: 0, ..last }));
        assert!(baseline.complete());
        let mut corrupt = chunks.remove(0);
        *corrupt.last_mut().unwrap() = 255;
        assert!(Chunk::read(&corrupt).is_none());
    }

    #[test]
    fn guest_waits_for_host_snapshot_and_game_thread_and_can_cancel() {
        exercise_join(true);
    }

    #[test]
    fn incompatible_host_is_rejected_before_travel() {
        exercise_join(false);
    }

    fn exercise_join(v2: bool) {
        let _guard = crate::TEST_INPUT_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let _ = leave_lobby();
        let old_auto = COOP_AUTO_TP_HOST.swap(false, Ordering::Relaxed);
        let sock = UdpSocket::bind("127.0.0.1:0").unwrap();
        sock.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        assert!(start_join_lobby_async(
            sock.local_addr().unwrap().to_string(),
            "Guest".into()
        ));
        let (_, dst) = sock.recv_from(&mut [0u8; 512]).unwrap();
        let start = Instant::now();
        while is_connecting() && start.elapsed() < Duration::from_secs(2) {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(view().unwrap().stage, Stage::Host);
        let local = LocalCoopFrame {
            pos: [45., 50., 5.],
            ..Default::default()
        };
        let raw = CoopPacket {
            kind: PKT_STATE,
            peer_id: 42,
            flags: FLAG_IS_HOST | FLAG_WORLD_POLICY_AUTH | FLAG_SYNC_WORLD,
            name: "Host".into(),
            hour: 15,
            minute: 24,
            weather_id: 3,
            seq: 1,
            pos: [43., 50., 5.],
            ext_action_flags: EXT_ACT_MASK,
            ..Default::default()
        }
        .encode();
        assert_eq!(traffic(&raw), None);
        let host = if v2 {
            ready::State::host(&raw, true, &[], 0).bytes().to_vec()
        } else {
            host_state(&raw, true).to_vec()
        };
        assert_eq!(
            CoopPacket::decode(&host).unwrap().ext_action_flags,
            EXT_ACT_MASK
        );
        sock.send_to(&host, dst).unwrap();
        let tick = || {
            COOP_RUNTIME
                .lock()
                .unwrap()
                .transport
                .as_ref()
                .unwrap()
                .wait_for_input(1);
            tick_network_and_peers(&local)
        };
        let initial = tick();
        if !v2 {
            assert!(initial.auto_teleport_pos.is_none() && initial.sync_clock.is_none());
            assert!(JOIN.lock().unwrap().as_ref().unwrap().incompatible);
            assert!(!poll());
            assert!(!is_active());
            set_auto_tp_host(old_auto);
            return;
        }
        let generation = current_session_gen();
        let frame = |live| applied(generation, false, live, true, false);
        frame(true);
        assert_eq!(view().unwrap().stage, Stage::Traffic);
        tick_network_and_peers(&local);
        frame(true);
        assert_eq!(view().unwrap().stage, Stage::Traffic);
        frame(false);
        assert_eq!(view().unwrap().stage, Stage::Characters);
        for id in [88, 42] {
            let mut ws = encode_world_sync_chunks(id, &[], &[]).remove(0);
            label(&mut ws, 1, 0, 1);
            sock.send_to(&ws, dst).unwrap();
            tick();
            if id == 88 {
                frame(true);
                assert_eq!(view().unwrap().stage, Stage::Traffic);
            }
        }
        applied(generation, true, true, true, false);
        assert_eq!(view().unwrap().stage, Stage::Apply);
        applied(generation.wrapping_sub(1), false, true, true, false);
        assert_ne!(view().unwrap().percent, 100);

        let guest = COOP_RUNTIME.lock().unwrap().local_peer_id;
        let send = |seq, echo| {
            let mut pkt = CoopPacket::decode(&raw).unwrap();
            pkt.seq = seq;
            let mut state = ready::State::host(&pkt.encode(), true, &[], 0);
            if echo != 0 {
                state.append(guest, echo);
            }
            sock.send_to(state.bytes(), dst).unwrap();
            tick();
        };
        send(2, 0);
        // Delayed packets must not roll the applied world back.
        let mut old = CoopPacket::decode(&raw).unwrap();
        old.hour = 7;
        old.weather_id = 1;
        old.pos = [800., 400., 5.];
        set_auto_tp_host(true);
        sock.send_to(ready::State::host(&old.encode(), true, &[], 0).bytes(), dst)
            .unwrap();
        let stale = tick();
        assert_eq!(stale.auto_teleport_pos, None);
        assert_eq!(stale.sync_clock, None);
        assert!(dist3(stale.peers[0].interp_pos, local.pos) < 10.0);
        let during_load = tick_game_network(&local, true);
        assert_eq!(during_load.sync_clock, None);
        applied(generation, false, true, true, true);
        assert_eq!(view().unwrap().stage, Stage::Streaming);
        let after = tick_network_and_peers(&local);
        assert_eq!(after.sync_clock, Some((15, 24)));
        assert_eq!(after.sync_weather, Some(3));
        assert_eq!(tick_network_and_peers(&local).sync_clock, None);
        applied(generation, false, true, false, false);
        assert_eq!(view().unwrap().stage, Stage::Vehicles);
        assert_eq!(ticket(42), None);
        frame(true);
        assert_eq!(outgoing(42, false), ready::Message::Snapshot);
        let mut ws = encode_world_sync_chunks(42, &[], &[]).remove(0);
        label(&mut ws, 2, 0, 1);
        sock.send_to(&ws, dst).unwrap();
        tick();
        frame(true);
        assert_eq!(view().unwrap().stage, Stage::Confirm);
        assert_eq!(outgoing(42, true), ready::Message::Joining);
        let first = ticket(42).unwrap();
        assert_eq!(ticket(43), None);
        waiting_for_engine();
        assert_eq!(ticket(42), None);
        send(3, first);
        frame(true);
        let second = ticket(42).unwrap();
        assert_ne!(first, second);
        send(4, first);
        frame(true);
        assert_eq!(view().unwrap().stage, Stage::Confirm);
        send(5, second);
        frame(true);
        assert_eq!(view().unwrap().percent, 100);
        assert_eq!(outgoing(42, false), ready::Message::Guest);
        assert_eq!(ticket(42), None);
        cancel();
        assert!(!visible() && !is_active());
        set_auto_tp_host(old_auto);
    }
}
