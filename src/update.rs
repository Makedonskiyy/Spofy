//! Startup UI is armed by the game proxy only. Neither previews nor tests contact GitHub.
mod package;
pub(crate) use package::{download_photos, photo_label, photos_result};
use crate::menu::{MenyooState, online_panel::Rect};
use std::sync::{
    OnceLock,
    atomic::{AtomicBool, AtomicU8, Ordering::*},
};
use std::time::{Duration, Instant};

pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");
const ROLE: &str = if cfg!(feature = "coop-standalone") {
    "online"
} else if cfg!(feature = "coop") {
    "both"
} else {
    "trainer"
};
pub(crate) const LABEL: &str = if cfg!(feature = "coop-standalone") {
    "Online"
} else if cfg!(feature = "coop") {
    "Trainer + Online"
} else {
    "Trainer"
};
const MANUAL: &str = "https://github.com/Makedonskiyy/Spofy/releases/latest";

#[derive(Clone, Copy)]
struct Client {
    dll: &'static str,
    wine: bool,
}
static CLIENT: OnceLock<Client> = OnceLock::new();
static OFFER: OnceLock<package::Offer> = OnceLock::new();
static ACTIVE: AtomicBool = AtomicBool::new(false);
static MODAL: AtomicBool = AtomicBool::new(false);
static EVENT: AtomicU8 = AtomicU8::new(0);
const START: u8 = 1;
const AVAILABLE: u8 = 2;
const DONE: u8 = 3;
const FAILED: u8 = 4;

pub fn arm_startup(dll: &'static str, wine: bool) {
    if CLIENT.set(Client { dll, wine }).is_ok() {
        EVENT.store(START, Release);
    }
}
pub(crate) fn active() -> bool {
    ACTIVE.load(Acquire) || EVENT.load(Acquire) != 0
}
pub(crate) fn modal() -> bool {
    MODAL.load(Acquire)
}

fn check() {
    let Some(&client) = CLIENT.get() else { return };
    let _ = std::thread::Builder::new()
        .name("spofy-release".into())
        .spawn(move || {
            crate::diagnostics::event(if client.wine {
                "update.wine"
            } else {
                "update.windows"
            });
            match package::check(client) {
                Ok(Some(offer)) => {
                    let _ = OFFER.set(offer);
                    EVENT.store(AVAILABLE, Release);
                }
                Ok(None) => {}
                Err(_) => crate::diagnostics::event("update.check.unavailable"),
            }
        });
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Page {
    #[default]
    Hidden,
    Loaded,
    Offer,
    Download,
    Restart,
    Error,
}
#[derive(Default, Clone, Debug)]
pub(crate) struct Startup {
    pub page: Page,
    pub selected: usize,
    pub pointing: bool,
    deadline: Option<Instant>,
    keys: Option<u8>,
    armed: bool,
}
impl Startup {
    pub fn version(&self) -> &'static str {
        OFFER.get().map_or("", |o| o.version.as_str())
    }
    pub fn automatic(&self) -> bool {
        self.page == Page::Offer && OFFER.get().is_some_and(|o| o.package.is_some())
    }
    fn show(&mut self, page: Page, now: Instant) {
        self.page = page;
        self.deadline = match page {
            Page::Loaded => Some(now + Duration::from_secs(5)),
            Page::Restart => Some(now + Duration::from_secs(9)),
            _ => None,
        };
        self.selected = 1; // Never default to installing on an incidental Enter/A press.
        self.keys = None;
        self.pointing = false;
        self.armed = false;
        MODAL.store(matches!(page, Page::Offer | Page::Error), Release);
        ACTIVE.store(page != Page::Hidden, Release);
    }
    pub fn poll(&mut self, now: Instant, busy: bool) -> bool {
        let before = self.page;
        if !busy && EVENT.load(Acquire) != 0 {
            match EVENT.swap(0, AcqRel) {
                START => {
                    self.show(Page::Loaded, now);
                    check();
                }
                AVAILABLE => self.show(Page::Offer, now),
                DONE => self.show(Page::Restart, now),
                FAILED => self.show(Page::Error, now),
                _ => {}
            }
        }
        if self.deadline.is_some_and(|end| now >= end) {
            self.show(Page::Hidden, now);
        }
        before != self.page
    }

    fn choose(&mut self, n: usize) {
        if !matches!(self.page, Page::Offer | Page::Error) {
            return;
        }
        if n == 0 && self.automatic() {
            let Some(pkg) = OFFER.get().and_then(|o| o.package.as_ref()) else {
                return;
            };
            self.show(Page::Download, Instant::now());
            if std::thread::Builder::new()
                .name("spofy-install".into())
                .spawn(move || {
                    let result =
                        std::panic::catch_unwind(|| pkg.install().is_ok()).unwrap_or(false);
                    crate::diagnostics::event(if result {
                        "update.installed"
                    } else {
                        "update.install.failed"
                    });
                    EVENT.store(if result { DONE } else { FAILED }, Release);
                })
                .is_err()
            {
                EVENT.store(FAILED, Release);
            }
        } else {
            if n != 1 && !crate::menu::open_url_shell_execute(MANUAL) {
                self.show(Page::Error, Instant::now());
                return;
            }
            self.show(Page::Hidden, Instant::now());
        }
    }
    pub fn mouse(&mut self, pos: (i32, i32), left: bool, right: bool) {
        self.pointing = true;
        let w = crate::render::active_logical_canvas_w() as i32;
        let (_, buttons) = geometry(w);
        if right {
            self.choose(1);
        } else if let Some(i) = buttons
            .iter()
            .take(if self.automatic() { 3 } else { 2 })
            .position(|b| b.hit(pos))
        {
            if left && self.armed {
                self.choose(i);
            }
        }
    }
    fn navigate(&mut self, pressed: u8) {
        if pressed == 0 {
            return;
        }
        self.pointing = false;
        let count = if self.automatic() { 3 } else { 2 };
        if pressed & 1 != 0 {
            self.choose(1);
        } else if pressed & 2 != 0 {
            self.selected = (self.selected + count - 1) % count;
        } else if pressed & 4 != 0 {
            self.selected = (self.selected + 1) % count;
        } else if pressed & 8 != 0 {
            self.choose(self.selected);
        }
    }
    pub fn keyboard(&mut self) -> bool {
        let down = crate::key_down;
        self.armed |= !down(1);
        let keys = down(0x1b) as u8
            | (((down(0x25) || down(0x26)) as u8) << 1)
            | (((down(0x27) || down(0x28) || down(9)) as u8) << 2)
            | ((down(13) as u8) << 3);
        let pressed = keys & !self.keys.replace(keys).unwrap_or(keys);
        self.navigate(pressed);
        if pressed != 0 && !modal() {
            crate::arm_capture_close_latch(if pressed & 1 != 0 { 0x1b } else { 0x0d });
        }
        pressed != 0
    }
    pub fn pad(&mut self, edges: u32) {
        self.navigate(
            (edges & 8 != 0) as u8
                | (((edges & 0x140 != 0) as u8) << 1)
                | (((edges & 0x280 != 0) as u8) << 2)
                | (((edges & 4 != 0) as u8) << 3),
        );
    }
}

pub(crate) fn geometry(w: i32) -> (Rect, [Rect; 3]) {
    let width = (w - 40).clamp(240, 670);
    let x = (w - width) / 2;
    let bw = ((width - 42) / 2).min(202);
    (
        Rect(x, 414, width, 252),
        [
            Rect(w / 2 - bw - 6, 543, bw, 42),
            Rect(w / 2 + 6, 543, bw, 42),
            Rect(w / 2 - bw, 599, bw * 2, 42),
        ],
    )
}

pub(crate) fn poll(s: &mut MenyooState, now: Instant) -> bool {
    if !active() {
        return false;
    }
    let busy = s.is_open || crate::coop::loading::visible() || s.driver_focused();
    if s.startup.poll(now, busy) {
        s.dirty = true;
        if modal() {
            s.panel.pointer = None;
        }
    }
    s.startup.page != Page::Hidden
}

#[cfg(test)]
mod tests;
