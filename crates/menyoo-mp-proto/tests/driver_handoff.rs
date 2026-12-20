use menyoo_mp_proto::{CoopEvent, CoopEventKind, DriverHandoff, DriverStep::*};

#[test]
fn handoff_requires_matching_roles_and_exact_framing() {
    let h = DriverHandoff {
        driver: 10,
        passenger: 20,
        vehicle: 1 << 41,
        epoch: 5,
        token: 1 << 55,
        seat: 7,
    };
    for (peer_id, step) in [
        (10, Offer),
        (20, Accept),
        (10, Grant),
        (20, Done),
        (10, Abort),
        (20, Abort),
    ] {
        let evt = CoopEvent {
            peer_id,
            kind: CoopEventKind::DriverHandoff(h, step),
        };
        let bytes = evt.encode();
        assert_eq!(bytes.len(), 42);
        assert_eq!(CoopEvent::decode(&bytes), Some(evt));
        assert!(CoopEvent::decode(&bytes[..41]).is_none());
        for (index, value) in [(8, 30), (12, 0), (12, 6), (41, 0), (41, 8), (41, 255)] {
            let mut invalid = bytes.clone();
            invalid[index] = value;
            assert!(CoopEvent::decode(&invalid).is_none());
        }
        if step != Abort {
            assert!(!h.valid_sender(step, 30 - peer_id));
        }
    }
    for bad in [
        DriverHandoff { passenger: 10, ..h },
        DriverHandoff { vehicle: 0, ..h },
        DriverHandoff { epoch: 0, ..h },
        DriverHandoff {
            epoch: u32::MAX - 1,
            ..h
        },
        DriverHandoff { token: 0, ..h },
    ] {
        assert!(!bad.valid_sender(Offer, 10));
    }
}
