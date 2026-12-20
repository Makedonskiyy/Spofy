//! Session UDP worker. The game tick owns protocol and entity state.
use super::{MAX_UDP_PAYLOAD, coop_now_ms, send_socket};
use spofy_mp_proto::{COOP_MAGIC, PKT_STATE, PKT_WORLD_SYNC, RELAY_MAGIC, RLY_RELAY_FORWARD};
use std::collections::VecDeque;
use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Lane {
    World,
    Motion,
    Control,
}

fn lane(bytes: &[u8]) -> Lane {
    let payload = if bytes.starts_with(&RELAY_MAGIC) && bytes.get(5) == Some(&RLY_RELAY_FORWARD) {
        bytes.get(24..).unwrap_or_default()
    } else {
        bytes
    };
    if payload.starts_with(&COOP_MAGIC) {
        match payload.get(5).copied() {
            Some(PKT_WORLD_SYNC) => return Lane::World,
            Some(PKT_STATE) => return Lane::Motion,
            _ => {}
        }
    }
    Lane::Control
}

struct Frame {
    addr: SocketAddr,
    at: u64,
    data: Box<[u8]>,
    lane: Lane,
}

// Preserve receive order (including HELLO before state and BYE after it).
// Under pressure reclaim old ambient snapshots before gameplay or control.
#[derive(Default)]
struct Queue(VecDeque<Frame>);

impl Queue {
    fn push(&mut self, data: &[u8], addr: SocketAddr, at: u64, limit: usize) -> bool {
        let priority = lane(data);
        if self.0.len() >= limit {
            crate::diagnostics::QUEUE_DROP.add(1);
            let victim = [Lane::World, Lane::Motion]
                .into_iter()
                .filter(|kind| *kind <= priority)
                .find_map(|kind| self.0.iter().position(|f| f.lane == kind));
            let Some(index) = victim else { return false };
            self.0.remove(index);
        }
        self.0.push_back(Frame {
            data: data.into(),
            addr,
            at,
            lane: priority,
        });
        true
    }
}

#[derive(Default)]
struct Shared {
    input: Mutex<Queue>,
    // Fixed test batches need one uninterrupted consuming tick. The worker
    // still receives real datagrams, then yields the queue to the fixture.
    #[cfg(test)]
    batch_reserved: Mutex<bool>,
    motion: Mutex<Queue>,
    world: Mutex<Queue>,
    stop: AtomicBool,
}

pub(super) struct Transport {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
}

impl Transport {
    pub(super) fn start(main: &UdpSocket, v4: Option<&UdpSocket>) -> io::Result<Self> {
        let main = main.try_clone()?;
        let v4 = v4.map(UdpSocket::try_clone).transpose()?;
        main.set_nonblocking(true)?;
        if let Some(sock) = &v4 {
            sock.set_nonblocking(true)?;
        }
        let shared = Arc::new(Shared::default());
        let io = shared.clone();
        let worker = thread::Builder::new()
            .name("menyoo-udp".into())
            .spawn(move || {
                let mut buf = [0u8; MAX_UDP_PAYLOAD + 64];
                while !io.stop.load(Ordering::Acquire) {
                    let mut busy = false;
                    for socket in std::iter::once(&main).chain(v4.iter()) {
                        for _ in 0..64 {
                            #[cfg(test)]
                            let reserved = io.batch_reserved.lock().unwrap();
                            #[cfg(test)]
                            if *reserved {
                                break;
                            }
                            let Ok(mut q) = io.input.lock() else { return };
                            match socket.recv_from(&mut buf) {
                                Ok((n, addr)) if n >= 8 => {
                                    q.push(&buf[..n], addr, coop_now_ms(), 512);
                                    busy = true;
                                }
                                Ok(_) => {}
                                Err(err) => {
                                    if err.kind() != io::ErrorKind::WouldBlock {
                                        crate::diagnostics::RX_ERR.add(1);
                                    }
                                    break;
                                }
                            }
                        }
                    }
                    // Weighted service keeps ambient traffic progressing under motion load.
                    for (queue, budget, ttl) in [(&io.motion, 32, 120), (&io.world, 8, 320)] {
                        for _ in 0..budget {
                            let Some(f) = queue.lock().ok().and_then(|mut q| q.0.pop_front())
                            else {
                                break;
                            };
                            if coop_now_ms().saturating_sub(f.at) <= ttl {
                                send_socket(Some(&main), v4.as_ref(), &f.data, f.addr);
                            } else {
                                crate::diagnostics::EXPIRED.add(1);
                            }
                            busy = true;
                        }
                    }
                    if !busy {
                        thread::park_timeout(Duration::from_millis(1));
                    }
                }
            })?;
        Ok(Self {
            shared,
            worker: Some(worker),
        })
    }

    #[cfg(test)]
    pub(super) fn pending_input(&self) -> usize {
        self.shared.input.lock().unwrap().0.len()
    }

    #[cfg(test)]
    pub(super) fn wait_for_input(&self, count: usize) {
        let start = std::time::Instant::now();
        assert!(count > 0);
        loop {
            // Same lock order as the worker. After the handoff the next
            // socket poll cannot interfere with an already delivered batch.
            {
                let mut reserved = self.shared.batch_reserved.lock().unwrap();
                if self.pending_input() >= count {
                    *reserved = true;
                    return;
                }
            }
            assert!(
                start.elapsed() < Duration::from_secs(1),
                "missing loopback datagrams"
            );
            thread::sleep(Duration::from_millis(1));
        }
    }

    pub(super) fn recv(
        &self,
        out: &mut [u8],
        main: &UdpSocket,
        paired: Option<&UdpSocket>,
    ) -> io::Result<(usize, SocketAddr, u64)> {
        // A queue lock held for a nonblocking receive is not an empty queue.
        // Retry briefly, with a hard bound so a preempted worker cannot stall rendering.
        let mut input = self.shared.input.try_lock().or_else(|_| {
            for _ in 0..64 {
                std::hint::spin_loop();
                if let Ok(q) = self.shared.input.try_lock() {
                    return Ok(q);
                }
            }
            Err(io::ErrorKind::WouldBlock)
        })?;
        if let Some(frame) = input.0.pop_front() {
            #[cfg(test)]
            if input.0.is_empty() {
                drop(input);
                *self.shared.batch_reserved.lock().unwrap() = false;
            }
            let n = frame.data.len();
            if n > out.len() {
                return Err(io::ErrorKind::InvalidData.into());
            }
            out[..n].copy_from_slice(&frame.data);
            return Ok((n, frame.addr, frame.at));
        }
        // A Windows timer wake can miss an entire frame. While the worker is asleep
        // take a final nonblocking sample under the same queue lock to preserve order.
        for sock in std::iter::once(main).chain(paired) {
            if let Ok((n, addr)) = sock.recv_from(out) {
                return Ok((n, addr, coop_now_ms()));
            }
        }
        Err(io::ErrorKind::WouldBlock.into())
    }

    pub(super) fn enqueue(&self, data: &[u8], addr: SocketAddr) -> Option<bool> {
        let queue = match lane(data) {
            Lane::Control => return None, // session control and events bypass both data queues
            Lane::Motion => &self.shared.motion,
            Lane::World => &self.shared.world,
        };
        let mut q = queue.try_lock().ok()?;
        let accepted = q.push(data, addr, coop_now_ms(), 128);
        drop(q);
        self.worker.as_ref()?.thread().unpark();
        Some(accepted)
    }
}

impl Drop for Transport {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            worker.thread().unpark();
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn congestion_keeps_control_and_new_motion() {
        let a = "127.0.0.1:1234".parse().unwrap();
        let mut q = Queue::default();
        for (i, p) in [b"MYCP\x03\x01", b"MYCP\x03\x05", b"MYCP\x03\x02"]
            .iter()
            .enumerate()
        {
            assert!(q.push(*p, a, i as u64, 2));
        }
        assert_eq!(q.0[0].at, 0);
        assert_eq!(q.0[1].at, 2);
        assert!(!q.push(b"MYCP\x03\x05", a, 3, 2));
    }

    #[test]
    fn busy_input_defers_a_queued_packet_without_losing_it() {
        let sock = UdpSocket::bind("127.0.0.1:0").unwrap();
        sock.set_nonblocking(true).unwrap();
        let addr = sock.local_addr().unwrap();
        let io = Transport {
            shared: Arc::default(),
            worker: None,
        };
        let mut buf = [0; 128];
        // Model the worker holding the queue across a game tick.
        let mut input = io.shared.input.lock().unwrap();
        assert!(input.push(b"MYCP\x03\x02hi", addr, 42, 1));
        let err = io.recv(&mut buf, &sock, None).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::WouldBlock);
        drop(input);

        assert_eq!(io.pending_input(), 1);
        assert_eq!(io.recv(&mut buf, &sock, None).unwrap(), (8, addr, 42));
        assert_eq!(&buf[..8], b"MYCP\x03\x02hi");
        assert_eq!(io.pending_input(), 0);
    }

    #[test]
    fn loopback_batches_release_the_worker_after_the_last_packet() {
        let sock = UdpSocket::bind("127.0.0.1:0").unwrap();
        let other = UdpSocket::bind("127.0.0.1:0").unwrap();
        let worker = Transport::start(&sock, None).unwrap();
        let mut buf = [0; 128];
        for count in [2, 7, 1] {
            for seq in 0..count {
                other.send_to(&[seq as u8; 8], sock.local_addr().unwrap()).unwrap();
            }
            worker.wait_for_input(count);
            for seq in 0..count {
                assert!(*worker.shared.batch_reserved.lock().unwrap());
                let (n, _, _) = worker.recv(&mut buf, &sock, None).unwrap();
                assert_eq!(&buf[..n], &[seq as u8; 8]);
            }
            assert!(!*worker.shared.batch_reserved.lock().unwrap());
        }
    }

    #[test]
    fn loopback_io_survives_a_paused_game_tick_and_releases_port() {
        let sock = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = sock.local_addr().unwrap();
        let other = UdpSocket::bind("127.0.0.1:0").unwrap();
        other
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let worker = Transport::start(&sock, None).unwrap();
        other.send_to(b"MYCP\x03\x02hi", addr).unwrap();
        let mut buf = [0; 128];
        for _ in 0..200 {
            if !worker.shared.input.lock().unwrap().0.is_empty() {
                break;
            }
            thread::sleep(Duration::from_millis(2));
        }
        assert!(
            !worker.shared.input.lock().unwrap().0.is_empty(),
            "worker must drain while the tick is paused"
        );
        worker.recv(&mut buf, &sock, None).unwrap();
        assert_eq!(&buf[..8], b"MYCP\x03\x02hi");
        assert_eq!(
            worker.enqueue(&buf[..8], other.local_addr().unwrap()),
            Some(true)
        );
        assert_eq!(other.recv(&mut buf).unwrap(), 8);
        drop(worker);
        drop(sock);
        UdpSocket::bind(addr).unwrap();
    }
}
