//! Spofy join capability and two-way readiness on the existing state stream.
//! No new port, separate retransmit queue or changes to the 160-byte core.
use super::*;

const HEADER: usize = COOP_PACKET_SIZE + 12;
// Protocol generation plus release version, shared by every Windows proxy flavor.
const RELEASE: [u8; 8] = {
    let v = env!("CARGO_PKG_VERSION").as_bytes();
    let mut tag = 0xcbf29ce484222325_u64;
    let mut i = 0;
    while i < v.len() {
        tag = (tag ^ v[i] as u64).wrapping_mul(0x100000001b3);
        i += 1;
    }
    tag.to_le_bytes()
};
const GUEST: u8 = 3;
const SNAPSHOT: u8 = 4;
const JOINING: u8 = 5;
const MAX: usize = HEADER + MAX_LOBBY_PLAYERS as usize * 8;
const REQUEST: u8 = 2;
const FRESH_MS: u64 = 3000;

// Only a guest who opted out of teleporting and is actually outside the
// streaming bubble may join without spawning remote actors on both PCs.
// This bit belongs to the new ticket, never to the game's action flags.
const DISTANT_JOIN: u32 = 1 << 31;

pub(super) fn new_ticket(distant: bool) -> u32 {
    let nonce = (generate_peer_id() & !DISTANT_JOIN).max(1);
    if distant { nonce | DISTANT_JOIN } else { nonce }
}

pub(crate) fn distant_join(ticket: u32) -> bool {
    ticket & DISTANT_JOIN != 0
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(super) enum Message {
    #[default]
    Legacy,
    Host(u32),
    Guest,
    Joining,
    Snapshot,
    Request(u32),
}

pub(super) fn read(raw: &[u8], local: u32) -> Message {
    if raw.get(5) != Some(&PKT_STATE) || raw.len() > MAX {
        return Message::Legacy;
    }
    let Some([b'S', b'P', 3, flag, rest @ ..]) = raw.get(COOP_PACKET_SIZE..) else {
        return Message::Legacy;
    };
    let Some((release, payload)) = rest.split_at_checked(8) else {
        return Message::Legacy;
    };
    if release != RELEASE {
        return Message::Legacy;
    }
    if *flag == JOINING && payload.is_empty() {
        return Message::Joining;
    }
    if *flag == SNAPSHOT && payload.is_empty() {
        return Message::Snapshot;
    }
    if *flag == GUEST && payload.is_empty() {
        return Message::Guest;
    }
    if *flag > REQUEST || payload.len() % 8 != 0 || (*flag == REQUEST && payload.len() != 8) {
        return Message::Legacy;
    }
    let mut matched = 0;
    for pair in payload.chunks_exact(8) {
        let target = u32::from_le_bytes(pair[..4].try_into().unwrap());
        let nonce = u32::from_le_bytes(pair[4..].try_into().unwrap());
        if target == 0 || nonce == 0 {
            return Message::Legacy;
        }
        if target == local {
            if matched != 0 {
                return Message::Legacy;
            }
            matched = nonce;
        }
    }
    match (*flag, matched) {
        (REQUEST, 0) => Message::Legacy,
        (REQUEST, n) => Message::Request(n),
        (_, n) => Message::Host(n),
    }
}

// Updated only for accepted, sequenced states from the current room.
#[derive(Clone, Copy, Default)]
pub(super) struct Peer {
    pub capable: bool,
    pub message: Message,
    pub received: u64,
    confirmed: Option<u64>,
    pub(super) announced: bool,
}

impl Peer {
    pub(super) fn receive(&mut self, message: Message, arrival: u64) {
        if self.message != message {
            self.confirmed = None;
        }
        self.capable |= matches!(message, Message::Host(_));
        self.message = message;
        self.received = arrival;
    }

    pub(super) fn fresh(self, now: u64) -> bool {
        (self.received != 0 || self.message != Message::Legacy)
            && now.saturating_sub(self.received) < FRESH_MS
    }

    pub(super) fn request(self, now: u64) -> Option<u32> {
        match self.message {
            Message::Request(n) if now.saturating_sub(self.received) < FRESH_MS => Some(n),
            _ => None,
        }
    }

    pub(super) fn acknowledged(self, nonce: u32, now: u64) -> bool {
        nonce != 0
            && self.message == Message::Host(nonce)
            && now.saturating_sub(self.received) < FRESH_MS
    }

    pub(super) fn echo(self, now: u64) -> Option<u32> {
        self.confirmed
            .filter(|t| now.saturating_sub(*t) < FRESH_MS)?;
        self.request(now)
    }
}

// Called on the game thread only, after validating the guest's live entity.
pub(crate) fn confirm(generation: u64, guest: u32, nonce: u32, live: bool) {
    let Ok(mut rt) = COOP_RUNTIME.try_lock() else {
        return;
    };
    if generation != current_session_gen() || rt.mode != COOP_MODE_HOST {
        return;
    }
    let now = coop_now_ms();
    if let Some(p) = rt.peers.iter_mut().find(|p| p.peer_id == guest)
        && p.arrival.request(now) == Some(nonce)
    {
        if live && p.arrival.confirmed.is_none() {
            crate::diagnostics::event("net.guest_confirmed_in_game");
        }
        p.arrival.confirmed = live.then_some(now);
    }
}

pub(super) struct State {
    bytes: [u8; MAX],
    len: usize,
}

impl State {
    fn new(core: &[u8; COOP_PACKET_SIZE], flags: u8) -> Self {
        let mut bytes = [0; MAX];
        bytes[..COOP_PACKET_SIZE].copy_from_slice(core);
        bytes[COOP_PACKET_SIZE..COOP_PACKET_SIZE + 4].copy_from_slice(&[b'S', b'P', 3, flags]);
        bytes[COOP_PACKET_SIZE + 4..HEADER].copy_from_slice(&RELEASE);
        Self { bytes, len: HEADER }
    }

    pub(super) fn append(&mut self, target: u32, nonce: u32) {
        if self.len + 8 > MAX {
            return;
        }
        self.bytes[self.len..self.len + 4].copy_from_slice(&target.to_le_bytes());
        self.bytes[self.len + 4..self.len + 8].copy_from_slice(&nonce.to_le_bytes());
        self.len += 8;
    }

    pub(super) fn host(
        core: &[u8; COOP_PACKET_SIZE],
        traffic: bool,
        peers: &[RemotePeer],
        now: u64,
    ) -> Self {
        let mut state = Self::new(core, u8::from(traffic));
        for p in peers {
            if let Some(n) = p.arrival.echo(now) {
                state.append(p.peer_id, n);
            }
        }
        state
    }

    pub(super) fn joining(core: &[u8; COOP_PACKET_SIZE], snapshot: bool) -> Self {
        Self::new(core, if snapshot { SNAPSHOT } else { JOINING })
    }
    pub(super) fn guest(core: &[u8; COOP_PACKET_SIZE], host: u32, nonce: u32) -> Self {
        if host == 0 || nonce == 0 {
            return Self::new(core, GUEST);
        }
        let mut state = Self::new(core, REQUEST);
        state.append(host, nonce);
        state
    }

    pub(super) fn bytes(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn loopback_host_replies_only_after_the_engine_confirms_this_guest() {
        let _guard = crate::TEST_INPUT_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let (_, port) = host_lobby_ephemeral("Host").unwrap();
        let host = COOP_RUNTIME.lock().unwrap().local_peer_id;
        let guest = if host == 42 { 43 } else { 42 };
        let gen_id = current_session_gen();
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let pos = [400., 400., 10.];
        let frame = LocalCoopFrame {
            pos,
            ..Default::default()
        };
        let core = CoopPacket {
            peer_id: guest,
            pos,
            kind: PKT_STATE,
            seq: 1,
            name: "Guest".into(),
            ..Default::default()
        }
        .encode();
        let request = State::guest(&core, host, 42);
        socket
            .send_to(request.bytes(), ("127.0.0.1", port))
            .unwrap();
        COOP_RUNTIME
            .lock()
            .unwrap()
            .transport
            .as_ref()
            .unwrap()
            .wait_for_input(1);
        let actions = tick_network_and_peers(&frame);
        assert!(
            actions
                .peers
                .iter()
                .any(|p| p.peer_id == guest && p.join_ticket == Some(42))
        );
        let reply = || {
            let rt = COOP_RUNTIME.lock().unwrap();
            let state = State::host(&core, true, &rt.peers, coop_now_ms());
            read(state.bytes(), guest)
        };
        confirm(gen_id.wrapping_add(1), guest, 42, true);
        confirm(gen_id, guest, 41, true);
        confirm(gen_id, guest, 42, false);
        assert_eq!(reply(), Message::Host(0));
        confirm(gen_id, guest, 42, true);
        assert_eq!(reply(), Message::Host(42));
        let start = Instant::now();
        socket.set_nonblocking(true).unwrap();
        let mut buf = [0; 2048];
        loop {
            tick_network_and_peers(&frame);
            if let Ok((len, _)) = socket.recv_from(&mut buf)
                && read(&buf[..len], guest) == Message::Host(42)
            {
                break;
            }
            assert!(
                start.elapsed() < Duration::from_secs(2),
                "no confirmation on wire"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        confirm(gen_id, guest, 42, false);
        assert_eq!(reply(), Message::Host(0));
        let _ = leave_lobby();
    }

    #[test]
    fn only_a_fresh_in_game_confirmation_echoes_the_current_ticket() {
        let core = CoopPacket {
            kind: PKT_STATE,
            ext_action_flags: EXT_ACT_MASK,
            ..Default::default()
        }
        .encode();
        assert!(!distant_join(new_ticket(false)));
        assert!(distant_join(new_ticket(true)));
        let guest = State::guest(&core, 11, 77);
        assert_eq!(read(State::guest(&core, 11, 0).bytes(), 11), Message::Guest);
        assert_eq!(
            read(State::joining(&core, true).bytes(), 11),
            Message::Snapshot
        );
        assert_eq!(
            read(State::joining(&core, false).bytes(), 11),
            Message::Joining
        );
        let mut wrong = guest.bytes().to_vec();
        wrong[COOP_PACKET_SIZE + 4] ^= 1;
        assert_eq!(read(&wrong, 11), Message::Legacy);
        assert_eq!(read(&core, 11), Message::Legacy);
        let mut p = Peer::default();
        p.receive(read(guest.bytes(), 11), 50);
        assert_eq!(p.request(60), Some(77));
        assert_eq!(read(guest.bytes(), 12), Message::Legacy);
        assert_eq!(p.echo(60), None);
        p.confirmed = Some(61);
        assert_eq!(p.echo(62), Some(77));
        assert_eq!(p.echo(4000), None);
        p.receive(Message::Request(78), 63);
        assert_eq!(p.echo(64), None);
        let mut host = State::host(&core, true, &[], 50);
        host.append(2, 77);
        host.append(3, 78);
        assert_eq!(loading::traffic(host.bytes()), Some(true));
        assert_eq!(
            CoopPacket::decode(host.bytes()).unwrap().ext_action_flags,
            EXT_ACT_MASK
        );
        assert_eq!(read(host.bytes(), 3), Message::Host(78));
        assert_eq!(read(host.bytes(), 4), Message::Host(0));
        assert_eq!(read(&host.bytes()[..HEADER + 1], 3), Message::Legacy);
        p.receive(read(host.bytes(), 2), 70);
        assert!(p.acknowledged(77, 80));
        assert!(!p.acknowledged(78, 80));
        assert!(!p.acknowledged(77, 4000));
        p.receive(Message::Legacy, 90);
        assert!(p.capable && !p.acknowledged(77, 100));
    }
}

#[cfg(test)]
pub(super) fn test_guest(core: [u8; COOP_PACKET_SIZE]) -> Vec<u8> {
    State::guest(&core, 0, 0).bytes().to_vec()
}
#[cfg(test)]
pub(super) fn test_host(core: [u8; COOP_PACKET_SIZE]) -> Vec<u8> {
    State::host(&core, false, &[], 0).bytes().to_vec()
}
