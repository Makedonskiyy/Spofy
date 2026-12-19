//! Server-owned vehicle leases. The client already sends a per-driver ID and
//! monotone epoch. Keep released entries so reordered claims cannot revive them.
use super::{CoopEvent, CoopEventKind, HashMap, Instant};
use menyoo_mp_proto::VEH_OWN_FLAG_RELEASE;

const MAX_RECORDS: usize = 1024;

#[derive(Clone, Copy)]
struct Lease {
    owner: u32,
    epoch: u32,
    seats: u16,
    active: bool,
    updated: Instant,
}

impl Lease {
    fn packet(self, id: u64) -> Vec<u8> {
        CoopEvent {
            peer_id: self.owner,
            kind: CoopEventKind::VehOwnership {
                veh_net_id: id,
                owner_peer_id: self.owner,
                epoch: self.epoch,
                seat_mask: self.seats,
                flags: if self.active { 0 } else { VEH_OWN_FLAG_RELEASE },
            },
        }
        .encode()
    }
}

#[derive(Default)]
pub(super) struct Fleet(HashMap<u64, Lease>);

impl Fleet {
    pub(super) fn snapshots(&self) -> impl Iterator<Item = Vec<u8>> + '_ {
        self.0
            .iter()
            .filter(|(_, r)| r.active)
            .map(|(&id, r)| r.packet(id))
    }

    pub(super) fn retire(&mut self, driver: u32, now: Instant) -> Option<Vec<u8>> {
        let (&id, r) = self
            .0
            .iter_mut()
            .find(|(_, r)| r.active && r.owner == driver)?;
        r.active = false;
        r.seats = 0;
        r.updated = now;
        r.epoch = r.epoch.saturating_add(1);
        Some(r.packet(id))
    }

    /// Returns only server-approved packets. On a vehicle switch, clear the previous lease first.
    pub(super) fn apply(
        &mut self,
        sender: u32,
        event: &CoopEventKind,
        driving: impl Fn(u32) -> bool,
        now: Instant,
    ) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        let CoopEventKind::VehOwnership {
            veh_net_id: id,
            owner_peer_id,
            epoch,
            seat_mask,
            flags,
        } = *event
        else {
            return out;
        };
        let release = flags == VEH_OWN_FLAG_RELEASE;
        if sender == 0
            || owner_peer_id != sender
            || id == 0
            || epoch == 0
            || flags & !VEH_OWN_FLAG_RELEASE != 0
            || (release && seat_mask != 0)
            || (!release && !driving(sender))
        {
            return out;
        }
        match self.0.get(&id).copied() {
            None => {
                // Initial IDs are (assigned peer ID << 32) | nonzero local counter.
                if release || epoch != 1 || id >> 32 != u64::from(sender) || id as u32 == 0 {
                    return out;
                }
                if self.0.len() >= MAX_RECORDS {
                    let Some((&old, _)) = self
                        .0
                        .iter()
                        .filter(|(_, r)| !r.active)
                        .min_by_key(|(_, r)| r.updated)
                    else {
                        return out;
                    };
                    self.0.remove(&old);
                }
            }
            Some(prev) => {
                let repeat = epoch == prev.epoch && sender == prev.owner && release != prev.active;
                let next = prev.epoch.checked_add(1) == Some(epoch);
                if !repeat && !next {
                    return out;
                }
                if release {
                    if prev.owner != sender || (!prev.active && !repeat) {
                        return out;
                    }
                } else if prev.active
                    && (sender != prev.owner && driving(prev.owner)
                        || sender == prev.owner && !repeat)
                {
                    return out;
                }
            }
        }
        if !release
            && self
                .0
                .get(&id)
                .is_none_or(|r| !r.active || r.owner != sender)
            && let Some(previous) = self.retire(sender, now)
        {
            out.push(previous);
        }
        let lease = Lease {
            owner: sender,
            epoch,
            seats: seat_mask,
            active: !release,
            updated: now,
        };
        self.0.insert(id, lease);
        out.push(lease.packet(id));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn claim(owner: u32, epoch: u32, flags: u8) -> CoopEventKind {
        CoopEventKind::VehOwnership {
            veh_net_id: (1u64 << 32) | 1,
            owner_peer_id: owner,
            epoch,
            seat_mask: 0,
            flags,
        }
    }
    #[test]
    fn loopback_driver_is_preserved_for_late_join_and_released_on_disconnect() {
        use super::super::*;
        let srv = DedicatedServerHandle::spawn(ServerConfig {
            bind_addr: "127.0.0.1:0".into(),
            public: false,
            master_relays: Vec::new(),
            db_path: ":memory:".into(),
            resources_dir: "nonexistent_vehicle_test".into(),
            ..Default::default()
        })
        .unwrap();
        let addr = srv.local_addr();
        let join = |name: &str| {
            let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(1)))
                .unwrap();
            let req = DedicatedAuthRequest {
                peer_id: 0,
                pass_hash64: 0,
                platform: PlatformTag::PcWindows,
                player_uid: format!("uid_{name}"),
                display_name: name.into(),
            };
            socket.send_to(&req.encode(), addr).unwrap();
            let mut buf = [0; 1500];
            loop {
                let n = socket.recv(&mut buf).unwrap();
                if let Some(reply) = DedicatedAuthReply::decode(&buf[..n]) {
                    assert!(reply.accepted);
                    break;
                }
            }
            socket
        };
        let next = |socket: &UdpSocket| {
            let mut buf = [0; 1500];
            loop {
                let n = socket.recv(&mut buf).unwrap();
                if let Some(CoopEvent {
                    peer_id,
                    kind:
                        CoopEventKind::VehOwnership {
                            owner_peer_id,
                            epoch,
                            flags,
                            ..
                        },
                }) = CoopEvent::decode(&buf[..n])
                {
                    break (peer_id, owner_peer_id, epoch, flags);
                }
            }
        };
        let driver = join("Driver");
        let guest = join("Guest");
        let st = CoopStatePacket {
            kind: PKT_STATE,
            peer_id: 1,
            seq: 4,
            flags: FLAG_IN_VEHICLE,
            veh_model: 4,
            seat_idx: 0,
            pos: [12., 20., 5.],
            ..Default::default()
        };
        driver.send_to(&st.encode(), addr).unwrap();
        let stale = CoopStatePacket {
            seq: 3,
            flags: 0,
            ..st.clone()
        };
        driver.send_to(&stale.encode(), addr).unwrap();
        let evt = CoopEvent {
            peer_id: 1,
            kind: claim(1, 1, 0),
        };
        guest.send_to(&evt.encode(), addr).unwrap();
        driver.send_to(&evt.encode(), addr).unwrap();
        assert_eq!(next(&guest), (1, 1, 1, 0));
        let late = join("Late");
        assert_eq!(next(&late), (1, 1, 1, 0));
        driver
            .send_to(
                &CoopStatePacket {
                    kind: PKT_BYE,
                    ..st
                }
                .encode(),
                addr,
            )
            .unwrap();
        assert_eq!(next(&late), (1, 1, 2, VEH_OWN_FLAG_RELEASE));
        srv.stop();
    }

    #[test]
    fn only_a_driver_can_claim_and_only_the_owner_can_release() {
        let mut f = Fleet::default();
        let now = Instant::now();
        let mut accepted =
            |sender, event, driver| !f.apply(sender, &event, |_| driver, now).is_empty();
        assert!(!accepted(2, claim(1, 1, 0), true));
        assert!(!accepted(2, claim(2, 1, 0), true));
        assert!(!accepted(1, claim(1, 1, 0), false));
        assert!(accepted(1, claim(1, 1, 0), true));
        assert!(accepted(1, claim(1, 1, 0), true));
        assert!(!accepted(2, claim(2, 2, 0), true));
        assert!(!accepted(2, claim(2, 2, VEH_OWN_FLAG_RELEASE), true));
        assert!(!accepted(1, claim(1, u32::MAX, 0), true));
        assert!(accepted(1, claim(1, 2, VEH_OWN_FLAG_RELEASE), false));
        assert!(accepted(1, claim(1, 2, VEH_OWN_FLAG_RELEASE), false));
        assert!(!accepted(1, claim(1, 1, 0), true));
        assert!(accepted(2, claim(2, 3, 0), true));
        assert!(!accepted(1, claim(1, 4, VEH_OWN_FLAG_RELEASE), true));
        assert_eq!(f.snapshots().count(), 1);
        assert!(f.retire(2, now).is_some());
        assert_eq!(f.snapshots().count(), 0);
    }
}
