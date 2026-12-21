//! Startup UI is armed by the game proxy only. Neither previews nor tests contact GitHub.
mod package;
use crate::menu::{MenyooState, online_panel::Rect};
use std::sync::{
    OnceLock,
    atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering::*},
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
// The worker can finish before the first present. Keep the two events independent.
static START_PENDING: AtomicBool = AtomicBool::new(false);
const LOADED_FOR: Duration = Duration::from_secs(2);
const AVAILABLE: u8 = 2;
const DONE: u8 = 3;
const FAILED: u8 = 4;
const CURRENT: u8 = 5;
const UNAVAILABLE: u8 = 6;
static CHECKING: AtomicBool = AtomicBool::new(false);
static REQUESTED: AtomicBool = AtomicBool::new(false);
static INSTALLED: AtomicBool = AtomicBool::new(false);
static NEXT_CHECK: AtomicU64 = AtomicU64::new(u64::MAX);

fn due() -> bool {
    let next = NEXT_CHECK.load(Relaxed);
    next != u64::MAX && crate::monotonic_ms() >= next
}

pub fn arm_startup(dll: &'static str, wine: bool) {
    if CLIENT.set(Client { dll, wine }).is_ok() {
        START_PENDING.store(true, Release);
        // Called once from DX12 proxy initialization, outside DllMain.
        check();
    }
}
pub(crate) fn active() -> bool {
    ACTIVE.load(Acquire) || START_PENDING.load(Acquire) || EVENT.load(Acquire) != 0 || due()
}
pub(crate) fn modal() -> bool {
    MODAL.load(Acquire)
}

pub(crate) fn request_check() -> bool {
    if CLIENT.get().is_none() {
        return false;
    }
    if INSTALLED.load(Acquire) {
        EVENT.store(DONE, Release);
    } else if OFFER.get().is_some() {
        EVENT.store(AVAILABLE, Release);
    } else {
        REQUESTED.store(true, Release);
        check();
    }
    true
}

fn check() {
    let Some(&client) = CLIENT.get() else { return };
    if CHECKING.swap(true, AcqRel) {
        return;
    }
    NEXT_CHECK.store(u64::MAX, Relaxed);
    if std::thread::Builder::new()
        .name("spofy-release".into())
        .spawn(move || {
            crate::diagnostics::event(if client.wine {
                "update.wine"
            } else {
                "update.windows"
            });
            let result = std::panic::catch_unwind(|| package::check(client).ok())
                .ok()
                .flatten();
            let (event, delay) = match result {
                Some(Some(offer)) => {
                    crate::diagnostics::event(if offer.package.is_some() {
                        "update.available"
                    } else {
                        "update.manual_only"
                    });
                    let _ = OFFER.set(offer);
                    (AVAILABLE, None)
                }
                Some(None) => {
                    crate::diagnostics::event("update.current");
                    (CURRENT, Some(15 * 60_000))
                }
                None => {
                    crate::diagnostics::event("update.check.unavailable");
                    (UNAVAILABLE, Some(60_000))
                }
            };
            if let Some(ms) = delay {
                NEXT_CHECK.store(crate::monotonic_ms().saturating_add(ms), Relaxed);
            }
            CHECKING.store(false, Release);
            if REQUESTED.swap(false, AcqRel) || event == AVAILABLE {
                EVENT.store(event, Release);
            }
        })
        .is_err()
    {
        CHECKING.store(false, Release);
        NEXT_CHECK.store(crate::monotonic_ms() + 60_000, Relaxed);
        if REQUESTED.swap(false, AcqRel) {
            EVENT.store(UNAVAILABLE, Release);
        }
    }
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
            Page::Loaded => Some(now + LOADED_FOR),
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
                    INSTALLED.store(result, Release);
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
    if due() && !crate::coop::loading::visible() {
        check();
    }
    if !active() {
        return false;
    }
    let busy = s.is_open || crate::coop::loading::visible() || s.driver_focused();
    let event = EVENT.load(Acquire);
    if matches!(event, CURRENT | UNAVAILABLE)
        && EVENT.compare_exchange(event, 0, AcqRel, Acquire).is_ok()
    {
        let msg = if event == CURRENT {
            "Spofy is up to date"
        } else {
            "GitHub unavailable. Retrying in one minute"
        };
        s.push_toast(
            "Spofy",
            &crate::i18n::tr(msg),
            "",
            Duration::from_secs(4),
            false,
        );
        s.dirty = true;
    }
    let welcome = START_PENDING.swap(false, AcqRel) && s.cfg.startup_toast;
    if s.startup.page == Page::Loaded && (busy || !s.toasts.is_empty()) {
        s.startup.show(Page::Hidden, now);
        s.dirty = true;
    }
    if welcome && !busy && s.toasts.is_empty() && EVENT.load(Acquire) == 0 && s.startup.page == Page::Hidden {
        s.startup.show(Page::Loaded, now);
        s.dirty = true;
    }
    if s.startup.poll(now, busy) {
        if s.cfg.auto_install_updates && s.startup.automatic() {
            s.startup.choose(0);
        }
        s.dirty = true;
        if modal() {
            s.panel.pointer = None;
        }
    }
    s.startup.page != Page::Hidden
}

// Updating a DLL does not replace existing language packs.
pub(crate) fn translated(lang: &str, key: &str) -> Option<&'static str> {
    let n = match key {
        "Check for updates" => 0,
        "Check GitHub for a stable release" => 1,
        "Install updates automatically" => 2,
        "Install stable Spofy releases from GitHub. Restart the game to apply." => 3,
        "Checking for updates..." => 4,
        "Spofy is up to date" => 5,
        "GitHub unavailable. Retrying in one minute" => 6,
        _ => return None,
    };
    let code = if lang.starts_with("zh-") {
        lang
    } else {
        lang.split('-').next()?
    };
    let labels = match code {
        "ru" => [
            "Проверить обновления",
            "Найти стабильную версию на GitHub",
            "Автоустановка обновлений",
            "Устанавливать стабильные версии Spofy с GitHub. Нужен перезапуск игры.",
            "Проверка обновлений...",
            "Установлена последняя версия",
            "GitHub недоступен. Повторим через минуту",
        ],
        "de" => [
            "Nach Updates suchen",
            "Auf GitHub nach einer stabilen Version suchen",
            "Automatische Updates",
            "Stabile Spofy-Versionen von GitHub installieren. Spiel danach neu starten.",
            "Suche nach Updates...",
            "Spofy ist aktuell",
            "GitHub nicht erreichbar. Neuer Versuch in einer Minute",
        ],
        "es" => [
            "Buscar actualizaciones",
            "Buscar una versión estable en GitHub",
            "Actualización automática",
            "Instalar versiones estables de Spofy desde GitHub. Reinicia el juego para aplicarlas.",
            "Buscando actualizaciones...",
            "Spofy está al día",
            "GitHub no responde. Se reintentará en un minuto",
        ],
        "fr" => [
            "Vérifier les mises à jour",
            "Rechercher une version stable sur GitHub",
            "Mises à jour automatiques",
            "Installer les versions stables de Spofy depuis GitHub. Redémarrez ensuite le jeu.",
            "Recherche de mises à jour...",
            "Spofy est à jour",
            "GitHub indisponible. Nouvel essai dans une minute",
        ],
        "it" => [
            "Cerca aggiornamenti",
            "Cerca una versione stabile su GitHub",
            "Aggiornamenti automatici",
            "Installa le versioni stabili di Spofy da GitHub. Riavvia il gioco per applicarle.",
            "Ricerca aggiornamenti...",
            "Spofy è aggiornato",
            "GitHub non disponibile. Nuovo tentativo tra un minuto",
        ],
        "pt" => [
            "Verificar atualizações",
            "Buscar uma versão estável no GitHub",
            "Atualizações automáticas",
            "Instalar versões estáveis do Spofy pelo GitHub. Reinicie o jogo para aplicar.",
            "Buscando atualizações...",
            "O Spofy está atualizado",
            "GitHub indisponível. Nova tentativa em um minuto",
        ],
        "tr" => [
            "Güncellemeleri denetle",
            "GitHub'da kararlı sürüm ara",
            "Otomatik güncelleme",
            "GitHub'dan kararlı Spofy sürümlerini yükle. Ardından oyunu yeniden başlat.",
            "Güncellemeler denetleniyor...",
            "Spofy güncel",
            "GitHub'a erişilemiyor. Bir dakika sonra tekrar denenecek",
        ],
        "zh-CN" => [
            "检查更新",
            "在 GitHub 上检查稳定版本",
            "自动安装更新",
            "从 GitHub 安装 Spofy 稳定版。重启游戏后生效。",
            "正在检查更新...",
            "Spofy 已是最新版本",
            "无法连接 GitHub，将在一分钟后重试",
        ],
        "zh-TW" => [
            "檢查更新",
            "在 GitHub 上檢查穩定版本",
            "自動安裝更新",
            "從 GitHub 安裝 Spofy 穩定版。重新啟動遊戲後生效。",
            "正在檢查更新...",
            "Spofy 已是最新版本",
            "無法連線到 GitHub，將於一分鐘後重試",
        ],
        _ => return None,
    };
    Some(labels[n])
}

#[cfg(test)]
mod tests;
