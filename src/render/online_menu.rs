//! Full-screen Online, driven by the existing co-op action model.
mod cache;
mod startup;
#[cfg(feature = "coop")]
mod loading;
mod glyph;
pub(super) use cache::PanelCache;
#[cfg(all(test, feature = "coop"))]
mod tests;
use super::*;
use crate::{
    i18n::tr,
    menu::online_panel::{Layout, PAGES, Rect, destructive, group_before, secret},
};
use glyph::Glyph;

const fn rgb(r: u8, g: u8, b: u8) -> Rgba {
    Rgba::new(r, g, b, 255)
}
const BG: Rgba = rgb(17, 18, 20);
const RAIL: Rgba = rgb(30, 30, 31);
const TAB_MARK: Rgba = rgb(10, 103, 235);
const TILE: Rgba = rgb(28, 29, 32);
const LIT: Rgba = rgb(43, 43, 45);
const LINE: Rgba = rgb(53, 53, 55);
const INK: Rgba = rgb(249, 249, 250);
const SUB: Rgba = rgb(167, 167, 174);
const ACCENT: Rgba = rgb(72, 174, 255);
const DANGER: Rgba = rgb(255, 104, 97);
const GREEN: Rgba = rgb(89, 210, 124);
const BLUE: Rgba = rgb(110, 187, 254);
const INDIGO: Rgba = rgb(131, 147, 214);
const TEAL: Rgba = rgb(91, 204, 186);
const BOLD: MenuFont = MenuFont::PlayerName;
const REG: MenuFont = MenuFont::HudText;
const ICONS: [Glyph; 7] = [
    Glyph::Play,
    Glyph::Search,
    Glyph::Group,
    Glyph::Grid,
    Glyph::Sliders,
    Glyph::Chat,
    Glyph::Signal,
];
const TINT: [Rgba; 7] = [ACCENT, BLUE, TEAL, INDIGO, ACCENT, BLUE, GREEN];

struct Copybook {
    tabs: [&'static str; 7],
    guide: &'static str,
    cancel: &'static str,
    ok: &'static str,
    confirm: &'static str,
    join: &'static str,
    play: &'static str,
    select: &'static str,
    edit: &'static str,
    start: &'static str,
    settings: &'static str,
}
fn copybook(language: &str) -> Copybook {
    let [
        a,
        b,
        c,
        d,
        e,
        f,
        g,
        guide,
        cancel,
        ok,
        confirm,
        join,
        play,
        select,
        edit,
        start,
        settings,
    ] = match language.split(['-', '_']).next().unwrap_or("") {
        "ru" => [
            "Играть",
            "Сессии",
            "Игроки",
            "Режимы",
            "Моя сессия",
            "Интерфейс и чат",
            "Сеть",
            "Подсказка",
            "Отмена",
            "Готово",
            "Подтвердить",
            "Войти",
            "Играть",
            "Выбрать",
            "Изменить",
            "Создать сессию",
            "Настройки",
        ],
        "fr" => [
            "Jouer",
            "Salons",
            "Joueurs",
            "Modes",
            "Session",
            "Interface et chat",
            "Réseau",
            "Conseil",
            "Annuler",
            "Valider",
            "Confirmer",
            "Rejoindre",
            "Jouer",
            "Choisir",
            "Modifier",
            "Démarrer",
            "Paramètres",
        ],
        "de" => [
            "Spielen",
            "Lobbys",
            "Spieler",
            "Modi",
            "Sitzung",
            "HUD und Chat",
            "Netzwerk",
            "Hinweis",
            "Abbrechen",
            "Fertig",
            "Bestätigen",
            "Beitreten",
            "Spielen",
            "Wählen",
            "Ändern",
            "Spiel starten",
            "Einstellungen",
        ],
        "it" => [
            "Gioca",
            "Lobby",
            "Giocatori",
            "Modalità",
            "Sessione",
            "Interfaccia e chat",
            "Rete",
            "Suggerimento",
            "Annulla",
            "Fatto",
            "Conferma",
            "Entra",
            "Gioca",
            "Seleziona",
            "Modifica",
            "Inizia",
            "Impostazioni",
        ],
        "es" => [
            "Jugar",
            "Salas",
            "Jugadores",
            "Modos",
            "Sesión",
            "Interfaz y chat",
            "Red",
            "Ayuda",
            "Cancelar",
            "Listo",
            "Confirmar",
            "Unirse",
            "Jugar",
            "Elegir",
            "Editar",
            "Empezar",
            "Ajustes",
        ],
        "pt" => [
            "Jogar",
            "Salas",
            "Jogadores",
            "Modos",
            "Sessão",
            "Interface e chat",
            "Rede",
            "Dica",
            "Cancelar",
            "Pronto",
            "Confirmar",
            "Entrar",
            "Jogar",
            "Selecionar",
            "Editar",
            "Começar",
            "Configurações",
        ],
        "tr" => [
            "Oyna",
            "Lobiler",
            "Oyuncular",
            "Modlar",
            "Oturum",
            "Arayüz ve sohbet",
            "Ağ",
            "İpucu",
            "İptal",
            "Tamam",
            "Onayla",
            "Katıl",
            "Oyna",
            "Seç",
            "Düzenle",
            "Başla",
            "Ayarlar",
        ],
        "zh" if language.ends_with("TW") => [
            "遊玩",
            "大廳",
            "玩家",
            "模式",
            "遊戲",
            "介面與聊天",
            "網路",
            "提示",
            "取消",
            "完成",
            "確認",
            "加入",
            "遊玩",
            "選擇",
            "編輯",
            "開始遊戲",
            "設定",
        ],
        "zh" => [
            "游玩",
            "大厅",
            "玩家",
            "模式",
            "游戏",
            "界面和聊天",
            "网络",
            "提示",
            "取消",
            "完成",
            "确认",
            "加入",
            "游玩",
            "选择",
            "编辑",
            "开始游戏",
            "设置",
        ],
        _ => [
            "Play",
            "Lobbies",
            "Players",
            "Modes",
            "Session",
            "HUD & chat",
            "Network",
            "Quick guide",
            "Cancel",
            "Done",
            "Confirm",
            "Join",
            "Play",
            "Select",
            "Edit",
            "Start playing",
            "Settings",
        ],
    };
    Copybook {
        tabs: [a, b, c, d, e, f, g],
        guide,
        cancel,
        ok,
        confirm,
        join,
        play,
        select,
        edit,
        start,
        settings,
    }
}

fn page_idx(page: SubmenuId) -> usize {
    PAGES.iter().position(|p| *p == page).unwrap_or(0)
}

fn row_title(it: &MenuItem, ru: bool) -> String {
    match it.action {
        Action::CoopHostStoryCoop if ru => "Сюжетный кооператив".into(),
        Action::CoopHostFreeRoam if ru => "Свободный режим".into(),
        Action::CoopCycleStoryPartySize if ru => "Размер группы".into(),
        Action::CoopToggleSessionBar if ru => "Панель сессии".into(),
        Action::CoopKickPeer(_) if ru => {
            format!(
                "Исключить игрока «{}»",
                it.label.trim_start_matches("Kick ")
            )
        }
        Action::CoopBanPeer(_) if ru => {
            format!(
                "Заблокировать игрока «{}»",
                it.label.trim_start_matches("Ban (IP) ")
            )
        }
        Action::CoopTeleportToSpecificPeer(_) if ru => {
            format!(
                "Перейти к игроку «{}»",
                it.label.trim_start_matches("Teleport to ")
            )
        }
        Action::CoopBoardFriendsCar(_) if ru => "Сесть в машину игрока".into(),
        Action::CoopCopyLanIpv4 if ru => "Скопировать адрес хоста".into(),
        Action::CoopOpenPlayerDrawer(_) if ru => it
            .label
            .replace("[HOST]", "— Хост")
            .replace("[YOU]", "— Вы")
            .replace("[Partner]", "— Напарник"),
        Action::CoopOpenPlayerDrawer(_)
        | Action::CoopJoinLanHost(_)
        | Action::CoopJoinPublicRoom(_) => it.label.clone(),
        Action::OpenTextPrompt(TextPromptKind::CoopLobbyName) => tr("Lobby Name").into_owned(),
        Action::OpenSub(SubmenuId::CoopPlayers) if ru => format!(
            "Игроки и телепорт {}",
            it.label
                .split_once('(')
                .map_or(String::new(), |(_, s)| format!("({s}"))
        ),
        _ => tr(&it.label).into_owned(),
    }
}
fn field_value(action: Action, raw: &str, ru: bool) -> String {
    if matches!(action, Action::CoopHostStoryCoop | Action::CoopHostFreeRoam) {
        let vis = if raw.contains("[PW]") {
            tr("Room Password")
        } else if raw.contains("Private") {
            tr("Private Lobby")
        } else {
            tr("Public Lobby")
        };
        let count = raw
            .split(" — ")
            .find_map(|s| s.strip_suffix('P')?.parse::<u8>().ok());
        return match count {
            Some(n) if ru => format!(
                "{} — {}",
                if raw.contains("[PW]") {
                    "С паролем"
                } else if raw.contains("Private") {
                    "Приватная"
                } else {
                    "Открытая"
                },
                player_count(n)
            ),
            Some(n) => format!("{vis} — {n}"),
            None => vis.into_owned(),
        };
    }
    if ru {
        match action {
            Action::CoopCycleLobbyMaxPlayers => {
                if let Some(n) = raw
                    .split_whitespace()
                    .next()
                    .and_then(|n| n.parse::<u8>().ok())
                {
                    return player_count(n);
                }
            }
            Action::CoopAdjustNpcSyncCap | Action::CoopAdjustVehSyncCap => {
                return raw
                    .replace(" (Off)", " (выкл.)")
                    .replace(" Cars", " авто")
                    .replace(" NPCs", " NPC");
            }
            Action::CoopOpenPlayerDrawer(_) | Action::None
                if raw.contains("K:") && raw.contains(" D:") =>
            {
                return raw
                    .replace("HOST — ", "Хост — ")
                    .replace("YOU — ", "Вы — ")
                    .replace("PARTNER — ", "Напарник — ")
                    .replace("ms", " мс")
                    .replace("K:", "У:")
                    .replace("D:", "С:");
            }
            Action::CoopJoinPublicRoom(_) => {
                return raw
                    .replace("DEDICATED PW", "Сервер с паролем")
                    .replace("DEDICATED", "Сервер")
                    .replace("PASSWORD", "Пароль")
                    .replace("PUBLIC", "Открытая");
            }
            Action::CoopJoinSmartOrPrompt => return raw.replace("Clipboard: ", "Из буфера — "),
            _ => {}
        }
        if raw.starts_with("Relay changed") {
            return "Обновите список".into();
        }
    }
    tr(raw).into_owned()
}

fn player_count(n: u8) -> String {
    let label = match n {
        11..=14 => "игроков",
        _ if n % 10 == 1 => "игрок",
        _ if (2..=4).contains(&(n % 10)) => "игрока",
        _ => "игроков",
    };
    format!("{n} {label}")
}

fn section(it: &MenuItem, c: &Copybook, ru: bool) -> String {
    let raw = it.label.trim_matches('-').trim();
    if raw == "Online Co-Op" {
        return c.start.into();
    }
    if ru {
        for (en, label) in [
            ("Nearby LAN / VPN Lobbies", "Локальные сессии"),
            ("Public Online Lobbies", "Открытые сессии"),
            ("Connected Players", "Игроки в сессии"),
            ("Recent Relays", "Недавние узлы"),
        ] {
            if let Some(tail) = raw.strip_prefix(en) {
                return format!("{label}{tail}");
            }
        }
    }
    let full = tr(&it.label);
    if full != it.label {
        return full.trim_matches('-').trim().to_owned();
    }
    tr(raw).into_owned()
}

fn row_icon(it: &MenuItem, page: usize) -> (Glyph, Rgba) {
    use Action::*;
    use Glyph::*;
    match it.action {
        OpenSub(sub) => {
            let i = page_idx(sub);
            (ICONS[i], TINT[i])
        }
        CoopHostStoryCoop => (Book, ACCENT),
        CoopHostFreeRoam => (Road, TEAL),
        CoopToggleLoopbackPeer => (Split, BLUE),
        CoopPauseLoopback => (Split, INDIGO),
        CoopRideWithFriend | CoopBoardFriendsCar(_) | CoopDriverHandoff(..) | CoopAdjustVehSyncCap => (Car, TEAL),
        CoopBanPeer(_) => (Ban, DANGER),
        CoopStartStreetRace | CoopStopStreetRace => (Flag, TEAL),
        CoopStartChaosTogether | CoopStopChaosTogether => (Split, INDIGO),
        CoopStartInfectedTag | CoopStopInfectedTag | CoopToggleSharedWanted => (Star, BLUE),
        CoopSyncSpoonerMap | CoopToggleMinimapBlips => (Map, TEAL),
        CoopJoinSmartOrPrompt => (Key, BLUE),
        CoopSendTeleportInvite
        | CoopAcceptTeleportInvite
        | CoopToggleCompass
        | CoopClosePlayerDrawer => (Arrow, BLUE),
        CoopTeleportToPeer
        | CoopTeleportToSpecificPeer(_)
        | CoopTeleportToObjective
        | CoopToggleAutoTpHost => (Pin, BLUE),
        CoopCycleStoryPartySize
        | CoopCycleLobbyMaxPlayers
        | CoopSummonAllFriends
        | CoopShowPlayerListOverlay
        | CoopAdjustNpcSyncCap => (Group, BLUE),
        CoopOpenPlayerDrawer(_) | OpenTextPrompt(TextPromptKind::CoopPlayerName) => (User, TEAL),
        CoopToggleRevealUid => (Eye, BLUE),
        CoopCopyPlayerUid | CoopCopyRoomCode | CoopCopyIpv6 | CoopCopyLanIpv4 => (Copy, BLUE),
        CoopToggleLobbyPublic | CoopCycleRelayRegion | CoopHostLobby => (Globe, TEAL),
        OpenTextPrompt(TextPromptKind::CoopLobbyName) => (Pencil, BLUE),
        OpenTextPrompt(TextPromptKind::CoopJoinPassword | TextPromptKind::CoopRoomPassword) => {
            (Lock, INDIGO)
        }
        CoopToggleSessionBar => (Display, BLUE),
        CoopToggleNametags => (Tag, BLUE),
        CoopTogglePassiveMode | CoopToggleFriendlyFire | CoopToggleFairPlay => (Shield, BLUE),
        CoopRefreshPublicRooms | CoopProbeRegions | CoopRefreshLanHosts => (Search, ACCENT),
        CoopJoinPublicRoom(_) | CoopJoinLanHost(_) => (Globe, GREEN),
        a if destructive(a) => (Power, DANGER),
        Action::None => (Info, SUB),
        _ => (ICONS[page], TINT[page]),
    }
}
fn masked_input(kind: TextPromptKind, body: &str, reveal: bool) -> String {
    if reveal || !secret(kind, body) {
        return body.to_owned();
    }
    if kind == TextPromptKind::CoopRoomCode
        && let Some((code, pw)) = body.split_once(':')
    {
        return format!("{code}:{}", "•".repeat(pw.chars().count()));
    }
    "•".repeat(body.chars().count())
}

impl MenyooRenderer {
    fn panel_text(
        &mut self,
        s: &str,
        x: i32,
        cy: i32,
        max: i32,
        px: i32,
        bold: bool,
        color: Rgba,
    ) -> i32 {
        if max < 1 || s.is_empty() {
            return 0;
        }
        let font = if bold { BOLD } else { REG };
        let shown = fit_text_ellipsis(&mut self.text, s, font, px, bold, max);
        let (w, h) = self.text.measure(&shown, font, px, bold);
        self.text.draw(
            &mut self.canvas,
            &shown,
            x,
            cy - h / 2,
            font,
            px,
            bold,
            color,
            None,
        );
        w
    }
    fn panel_center(&mut self, s: &str, r: Rect, px: i32, color: Rgba) {
        let t = fit_text_ellipsis(&mut self.text, s, BOLD, px, true, r.2 - 16);
        let w = self.text.measure(&t, BOLD, px, true).0;
        self.panel_text(&t, r.0 + (r.2 - w) / 2, r.cy(), r.2, px, true, color);
    }
    fn panel_fill(&mut self, r: Rect, radius: f32, c: Rgba) {
        self.canvas.fill_rounded_rect(r.0, r.1, r.2, r.3, radius, c);
    }
    fn panel_outline(&mut self, r: Rect, rad: f32, c: Rgba) {
        self.canvas
            .stroke_rounded_rect(r.0, r.1, r.2, r.3, rad, rad, rad, rad, 1., c);
    }
    fn panel_close(&mut self, r: Rect, hover: bool) {
        if hover {
            self.panel_fill(r, 12., LIT)
        }
        let x = (r.0 + r.2 / 2) as f32;
        let y = r.cy() as f32;
        for sign in [-1., 1.] {
            self.canvas.draw_line(
                x - 9.,
                y - 9. * sign,
                x + 9.,
                y + 9. * sign,
                2.4,
                if hover { INK } else { SUB },
            );
        }
    }
    fn panel_arrow(&mut self, x: i32, y: i32, left: bool, c: Rgba) {
        let dx = if left { -3.5 } else { 3.5 };
        for dy in [-7., 7.] {
            self.canvas.draw_line(
                x as f32 - dx,
                y as f32 + dy,
                x as f32 + dx,
                y as f32,
                2.4,
                c,
            );
        }
    }

    pub(super) fn pad_keyboard(&mut self, s: &MenyooState) {
        let x = (self.canvas.logical_w() as i32 - 700) / 2;
        let ps = state_use_playstation_glyphs(s);
        let ru = s.cfg.language.starts_with("ru");
        self.panel_fill(Rect(x, 750, 700, 310), 18., RAIL);
        for (i, ch) in s.panel.keys.symbols().chars().take(50).enumerate() {
            let r = Rect(x + 22 + (i % 10) as i32 * 66, 766 + (i / 10) as i32 * 48, 61, 43);
            let active = i == s.panel.keys.index;
            self.panel_fill(r, 8., if active { ACCENT } else { LIT });
            let mut utf8 = [0; 4];
            let key: &str = if ch == ' ' { if ru { "Пробел" } else { "Space" } } else { ch.encode_utf8(&mut utf8) };
            self.panel_center(key, r, if ch == ' ' { 14 } else { 21 }, if active { BG } else { INK });
        }
        let hint = match (ps, ru) {
            (true, true) => "Крест  Ввод    Квадрат  Стереть    Треугольник  Готово    Круг  Назад    L1/R1  Язык",
            (true, false) => "Cross  Type    Square  Delete    Triangle  Done    Circle  Back    L1/R1  Layout",
            (false, true) => "A  Ввод     X  Стереть     Y  Готово     B  Назад     LB/RB  Раскладка",
            (false, false) => "A  Type     X  Delete     Y  Done     B  Back     LB/RB  Layout",
        };
        self.panel_center(hint, Rect(x + 10, 1008, 680, 42), if ps { 14 } else { 17 }, INK);
    }

    fn panel_key(&mut self, s: &MenyooState, x: i32, y: i32, back: bool) -> i32 {
        if s.using_controller && (back || s.text_prompt.is_none()) {
            let cx = x + 17;
            let (u, v) = (cx as f32, y as f32);
            self.canvas.fill_circle(u, v, 17., rgb(49, 51, 56));
            let ink = if back { DANGER } else { GREEN };
            if state_use_playstation_glyphs(s) {
                if back {
                    self.canvas.stroke_circle(u, v, 8.5, 2.7, ink);
                } else {
                    for dy in [-6., 6.] {
                        self.canvas
                            .draw_line(u - 6., v - dy, u + 6., v + dy, 2.7, ACCENT)
                    }
                }
            } else {
                self.panel_center(
                    if back { "B" } else { "A" },
                    Rect(x, y - 17, 34, 34),
                    19,
                    ink,
                );
            }
            34
        } else {
            let (key, w) = if back { ("Esc", 60) } else { ("Enter", 76) };
            let r = Rect(x, y - 18, w, 36);
            self.panel_fill(r, 8., rgb(53, 54, 59));
            self.panel_center(key, r, 17, INK);
            w
        }
    }

    fn panel_rail(
        &mut self,
        s: &MenyooState,
        g: &Layout,
        c: &Copybook,
        page: usize,
        mouse: Option<(i32, i32)>,
    ) {
        let hover = |r: Rect| mouse.is_some_and(|p| r.hit(p));
        self.canvas.fill_rect(0, 0, g.rail, 1080, RAIL);
        self.canvas.fill_rect(g.rail - 1, 0, 1, 1080, LINE);
        let x = g.left + 46;
        if hover(g.back) {
            self.panel_fill(g.back, 11., LIT);
        }
        self.panel_arrow(x + 10, g.back.cy(), true, SUB);
        self.panel_text(
            &tr("Back"),
            x + 36,
            g.back.cy(),
            166,
            21,
            true,
            if hover(g.back) { INK } else { SUB },
        );
        if s.cfg.show_instructional {
            self.panel_key(
                s,
                g.rail - 46 - if s.using_controller { 34 } else { 60 },
                g.back.cy(),
                true,
            );
        }

        for k in 0..3 {
            let xx = (x + 10 * k) as f32;
            self.canvas.draw_line(xx, 149., xx + 10., 117., 7., ACCENT);
        }
        let w = self.panel_text("Spofy", x + 46, 132, 160, 38, true, INK);
        let badge = Rect(x + 58 + w, 118, 74, 29);
        self.panel_fill(badge, 6., ACCENT);
        self.panel_center("ONLINE", badge, 14, BG);
        self.canvas.fill_rect(x, 191, 268, 1, LINE);
        for (i, &label) in c.tabs.iter().enumerate() {
            let r = g.tab(i);
            let active = i == page;
            let base = if active {
                rgb(27, 40, 59)
            } else if hover(r) {
                LIT
            } else {
                RAIL
            };
            if active {
                self.panel_fill(r, 11., base);
                self.panel_fill(Rect(r.0, r.1 + 10, 8, r.3 - 16), 4., TAB_MARK);
            } else if hover(r) {
                self.panel_fill(r, 10., base)
            }
            ICONS[i].tab(
                &mut self.canvas,
                x + 16,
                r.cy(),
                if active {
                    ACCENT
                } else if hover(r) {
                    INK
                } else {
                    SUB
                },
                base,
            );
            let font = if active { BOLD } else { REG };
            let text_x = x + 44;
            let max = r.0 + r.2 - text_x - 16;
            let px = (20..=24)
                .rev()
                .find(|&px| self.text.measure(label, font, px, true).0 <= max)
                .unwrap_or(20);
            let name = fit_text_ellipsis(&mut self.text, label, font, px, true, max);
            let h = self.text.measure(&name, font, px, true).1;
            self.text.draw(
                &mut self.canvas,
                &name,
                text_x,
                r.cy() - h / 2,
                font,
                px,
                true,
                if active || hover(r) {
                    INK
                } else {
                    rgb(176, 176, 183)
                },
                None,
            );
        }
        self.canvas.fill_rect(x, 587, 268, 1, LINE);
        self.panel_text(
            &crate::i18n::to_ui_uppercase(c.settings),
            x,
            614,
            268,
            16,
            true,
            SUB,
        );
        self.canvas.fill_rect(g.left, 944, g.rail - g.left, 1, LINE);
        if hover(g.profile) {
            self.panel_fill(g.profile, 12., LIT)
        }
        self.canvas
            .fill_circle((x + 19) as f32, g.profile.cy() as f32, 24., rgb(28, 53, 72));
        Glyph::User.draw(
            &mut self.canvas,
            x + 19,
            g.profile.cy(),
            ACCENT,
            rgb(28, 53, 72),
        );
        self.panel_text(
            &s.cfg.coop_player_name,
            x + 62,
            g.profile.cy() - 12,
            184,
            22,
            true,
            INK,
        );
        self.panel_text(
            &tr("Display Name"),
            x + 62,
            g.profile.cy() + 14,
            190,
            16,
            false,
            SUB,
        );
        self.panel_arrow(g.rail - 42, g.profile.cy(), false, SUB);
    }

    fn panel_row(
        &mut self,
        s: &MenyooState,
        it: &MenuItem,
        r: Rect,
        active: bool,
        c: &Copybook,
        page: usize,
    ) {
        let ru = s.cfg.language.starts_with("ru");
        if it.is_break {
            let title = crate::i18n::to_ui_uppercase(&section(it, c, ru));
            self.panel_text(&title, r.0, r.cy(), r.2, 18, true, SUB);
            return;
        }
        let y = r.cy();
        let right = r.0 + r.2;
        let base = if active { rgb(31, 35, 41) } else { TILE };
        self.panel_fill(r, 13., base);
        if active {
            // The chosen row follows the rounded leading edge only.
            self.canvas
                .fill_rounded_rect_corners(r.0, r.1, 32, r.3, 13., 0., 0., 13., ACCENT);
            self.canvas
                .fill_rounded_rect_corners(r.0 + 3, r.1, 32, r.3, 11., 0., 0., 11., base);
        }
        let (icon, tint) = row_icon(it, page);
        let icon_color = if active || page == 0 || page == 1 || destructive(it.action) {
            tint
        } else {
            SUB
        };
        icon.draw(&mut self.canvas, r.0 + 33, y, icon_color, base);
        let mut end = right - 20;
        let action = match it.action {
            Action::CoopHostStoryCoop | Action::CoopHostFreeRoam => Some(c.play),
            Action::CoopJoinSmartOrPrompt
            | Action::CoopJoinPublicRoom(_)
            | Action::CoopJoinLanHost(_)
            | Action::OpenTextPrompt(TextPromptKind::CoopJoinPassword) => Some(c.join),
            _ => None,
        };
        if let Some(label) = action {
            let label = crate::i18n::to_ui_uppercase(label);
            let width = (self.text.measure(&label, BOLD, 16, true).0 + 34).clamp(94, 148);
            let btn = Rect(right - 12 - width, y - 21, width, 42);
            self.panel_fill(btn, 9., if active { ACCENT } else { LIT });
            self.panel_center(&label, btn, 16, if active { BG } else { INK });
            end = btn.0 - 16;
        }
        let tag = match &it.right {
            ItemRight::SubmenuArrow => {
                self.panel_arrow(end - 9, y, false, if active { ACCENT } else { SUB });
                end -= 36;
                None
            }
            ItemRight::ToggleGlobe(on) | ItemRight::Tick(on) => {
                let track = Rect(end - 52, y - 14, 52, 28);
                self.panel_fill(track, 14., if *on { ACCENT } else { rgb(69, 69, 75) });
                self.canvas.fill_circle(
                    (track.0 + if *on { 38 } else { 14 }) as f32,
                    y as f32,
                    10.,
                    if *on { BG } else { INK },
                );
                end -= 76;
                None
            }
            ItemRight::Slider {
                text,
                adjustable: true,
            } => {
                let slider = Rect(right - 244, y - 22, 232, 44);
                self.panel_fill(slider, 10., rgb(20, 20, 21));
                let line = if active { ACCENT } else { SUB };
                self.panel_arrow(slider.0 + 23, y, true, line);
                self.panel_arrow(right - 35, y, false, line);
                let label = if ru && it.action == Action::CoopCycleStoryPartySize {
                    player_count(if s.cfg.coop_story_party_size >= 4 {
                        4
                    } else {
                        2
                    })
                } else {
                    field_value(it.action, text, ru)
                };
                self.panel_center(&label, Rect(slider.0 + 42, y - 22, 148, 44), 17, INK);
                end = slider.0 - 16;
                None
            }
            ItemRight::Slider { text, .. } | ItemRight::Tag(text) => Some(text.as_str()),
            _ if it.action == Action::OpenTextPrompt(TextPromptKind::CoopLobbyName) => {
                Some(s.cfg.coop_lobby_name.as_str())
            }
            _ => None,
        };
        if let Some(tag) = tag {
            let value = field_value(it.action, tag, ru);
            let shown = fit_text_ellipsis(
                &mut self.text,
                &value,
                REG,
                18,
                false,
                (end - r.0 - 320).max(130),
            );
            let w = self.text.measure(&shown, REG, 18, false).0;
            self.panel_text(&shown, end - w, y, w + 1, 18, false, SUB);
            end -= w + 18;
        }
        let danger = destructive(it.action) || it.label == "Connection Error";
        self.panel_text(
            &row_title(it, ru),
            r.0 + 58,
            y,
            end - r.0 - 58,
            22,
            true,
            if danger { DANGER } else { INK },
        );
    }

    fn panel_guide(&mut self, s: &MenyooState, g: &Layout, c: &Copybook, it: &MenuItem) {
        let inset = 28;
        let home = s.current_sub == SubmenuId::CoopOnline;
        let y = if home { 525 } else { 157 };
        let x = g.info + inset;
        let w = g.detail_width - inset * 2;
        self.panel_text(
            &crate::i18n::to_ui_uppercase(c.guide),
            g.info,
            y - 39,
            w,
            17,
            true,
            SUB,
        );
        self.canvas
            .fill_rect(g.info, y - 9, g.detail_width, 1, LINE);
        let y = y + 25;
        let ru = s.cfg.language.starts_with("ru");
        let title = row_title(it, ru);
        let desc = if ru {
            match it.action{
                Action::CoopTeleportToPeer | Action::CoopTeleportToSpecificPeer(_) if it.description.contains("Triangle")=>{
                    let key=if !s.using_controller{"F"}else if state_use_playstation_glyphs(s){"треугольник"}else{"Y"};
                    format!("Вы окажетесь рядом с игроком. Чтобы сесть к нему в машину, подойдите к ней и нажмите {key}.")
                }
                Action::CoopToggleNametags=>"Ник и расстояние видны над игроком. Полоска здоровья появляется при уроне, звёзды — при розыске.".into(),
                Action::OpenTextPrompt(TextPromptKind::CoopPlayerName)=>"Это имя увидят другие игроки в сессии, в чате и над вашим персонажем.".into(),
                Action::CoopToggleCompass=>"Если игрок находится за пределами экрана, стрелка рядом с его именем покажет направление.".into(),
                Action::None if it.description.starts_with("Relay changed")=>"Обновите список, чтобы найти сессии через выбранный сетевой узел.".into(),
                Action::CoopHostStoryCoop=>"Начните сюжетную игру вдвоём или вчетвером. Задания, кат-сцены и метки на карте будут общими для всей группы.".into(),
                Action::CoopHostFreeRoam=>"Создайте сессию в открытом мире. Код приглашения скопируется в буфер обмена, и вы сможете отправить его друзьям.".into(),
                Action::CoopJoinSmartOrPrompt=>"Введите короткий код сессии или вставьте приглашение через Ctrl+V. Если сессия закрыта паролем, добавьте его после двоеточия.".into(),
                Action::CoopCycleStoryPartySize=>"Выберите игру вдвоём или команду из четырёх игроков. Размер группы применяется при создании сюжетной сессии.".into(),
                Action::CoopToggleSessionBar=>"Показывает роль, название сессии, число игроков, приватность и пинг в верхней части экрана.".into(),
                _=>tr(&it.description).into_owned()
            }
        } else {
            tr(&it.description).into_owned()
        };
        let title_lines = wrap_text_max_lines(&mut self.text, &title, REG, 27, w - 20, 2);
        let mut cy = y + 18;
        for line in title_lines {
            self.panel_text(&line, x, cy, w, 26, true, INK);
            cy += 34;
        }
        cy += 10;
        let limit = if s.toasts.is_empty() { 895 } else { 708 };
        let lines = wrap_text_max_lines(
            &mut self.text,
            &desc,
            REG,
            20,
            w,
            ((limit - cy) / 29).clamp(1, 8) as usize,
        );
        for line in lines {
            self.panel_text(&line, x, cy, w, 20, false, SUB);
            cy += 29;
        }
        if let ItemRight::Tag(value) | ItemRight::Slider { text: value, .. } = &it.right
            && !value.is_empty()
            && cy < limit
            && !matches!(
                it.action,
                Action::CoopHostStoryCoop
                    | Action::CoopHostFreeRoam
                    | Action::CoopCycleStoryPartySize
            )
        {
            self.panel_text(
                &field_value(it.action, value, ru),
                x,
                cy + 14,
                w,
                18,
                true,
                if it.label == "Connection Error" {
                    DANGER
                } else {
                    ACCENT
                },
            );
        }
    }

    fn panel_modal(
        &mut self,
        s: &MenyooState,
        it: Option<&MenuItem>,
        c: &Copybook,
        g: &Layout,
        mouse: Option<(i32, i32)>,
        phase: f32,
    ) {
        let hover = |r: Rect| mouse.is_some_and(|p| r.hit(p));
        let input = s.text_prompt.as_ref();
        let armed = s
            .pending_confirm
            .filter(|(action, _)| it.is_some_and(|i| i.action == *action));
        if input.is_none() && armed.is_none() {
            return;
        }
        let (title, hint, submit) = if let Some(p) = input {
            let join = matches!(
                p.kind,
                TextPromptKind::CoopJoinAddr
                    | TextPromptKind::CoopJoinPassword
                    | TextPromptKind::CoopRoomCode
            );
            (
                tr(&p.title).into_owned(),
                if s.cfg.language.starts_with("ru") {
                    match p.kind{
                        TextPromptKind::CoopRoomPassword=>"Установите пароль для постоянного кода сессии. Чтобы убрать пароль, оставьте поле пустым.".into(),
                        TextPromptKind::CoopRoomCode=>"Введите код сессии или вставьте его через Ctrl+V. При необходимости добавьте пароль после двоеточия.".into(),
                        _=>tr(&p.hint).into_owned()
                    }
                } else {
                    tr(&p.hint).into_owned()
                },
                if join { c.join } else { c.ok },
            )
        } else if let Some(it) = it {
            (
                row_title(it, s.cfg.language.starts_with("ru")),
                tr(&it.description).into_owned(),
                c.confirm,
            )
        } else {
            return;
        };
        self.canvas.fill_rect(
            0,
            0,
            self.canvas.logical_w() as i32,
            1080,
            Rgba::new(0, 0, 0, 190),
        );
        let Rect(x, y, w, _) = g.dialog;
        self.panel_fill(g.dialog, 22., RAIL);
        self.panel_outline(g.dialog, 22., LINE);
        self.panel_close(g.dismiss, hover(g.dismiss));
        self.panel_text(
            "SPOFY  /  ONLINE",
            x + 40,
            y + 41,
            w - 120,
            14,
            true,
            if input.is_some() { ACCENT } else { DANGER },
        );
        self.panel_text(&title, x + 40, y + 89, w - 80, 28, true, INK);
        if let Some(p) = input {
            let field = Rect(x + 40, 472, w - 80, 68);
            self.panel_fill(field, 12., rgb(16, 16, 17));
            self.panel_outline(field, 12., ACCENT);
            let lock = secret(p.kind, &p.buffer);
            let icon = if lock { Glyph::Lock } else { Glyph::Pencil };
            icon.draw(&mut self.canvas, x + 74, 506, ACCENT, rgb(16, 16, 17));
            let txt = masked_input(p.kind, &p.buffer, s.panel.reveal);
            let mut shown = txt.as_str();
            let limit = if lock { 478 } else { 530 };
            while self.text.measure_volatile(shown, REG, 22, false).0 > limit {
                let Some(ch) = shown.chars().next() else {
                    break;
                };
                shown = &shown[ch.len_utf8()..];
            }
            let (tw, th) = self.text.measure_volatile(shown, REG, 22, false);
            self.text.draw_volatile(
                &mut self.canvas,
                shown,
                x + 102,
                506 - th / 2,
                REG,
                22,
                false,
                INK,
                None,
            );
            if (phase * 2.) as u32 % 2 == 0 {
                self.canvas.fill_rect(x + 105 + tw, 493, 2, 26, ACCENT);
            }
            if lock {
                let eye = if s.panel.reveal { Glyph::Eye } else { Glyph::EyeOff };
                eye.draw(
                    &mut self.canvas,
                    g.eye.0 + g.eye.2 / 2,
                    g.eye.cy(),
                    if hover(g.eye) || s.panel.reveal { ACCENT } else { SUB },
                    rgb(16, 16, 17),
                );
            }
        } else if let Some((_, since)) = armed {
            let remaining = (1.0 - since.elapsed().as_secs_f32() / 4.).clamp(0., 1.);
            self.canvas.fill_rect(x + 40, 610, w - 80, 3, LINE);
            self.canvas
                .fill_rect(x + 40, 610, ((w - 80) as f32 * remaining) as i32, 3, DANGER);
        }
        let yy = if input.is_some() { 564 } else { 526 };
        for (i, line) in wrap_text_max_lines(&mut self.text, &hint, REG, 17, w - 80, 3)
            .iter()
            .enumerate()
        {
            self.panel_text(line, x + 40, yy + i as i32 * 22, w - 80, 17, false, SUB);
        }
        self.panel_fill(g.cancel, 11., if hover(g.cancel) { LINE } else { LIT });

        self.panel_fill(
            g.submit,
            11.,
            if hover(g.submit) {
                INK
            } else if input.is_some() {
                ACCENT
            } else {
                DANGER
            },
        );
        for (mut r, back, label, color) in [
            (g.cancel, true, c.cancel, INK),
            (g.submit, false, submit, BG),
        ] {
            if s.using_controller && input.is_some() && !back {
                let key = if state_use_playstation_glyphs(s) { "△" } else { "Y" };
                self.panel_center(key, Rect(r.0 + 8, r.1, 38, r.3), 20, color);
                r.0 += 42;
                r.2 -= 42;
            } else if s.cfg.show_instructional {
                let w = self.panel_key(s, r.0 + 14, r.cy(), back) + 18;
                r.0 += w;
                r.2 -= w + 6;
            }
            self.panel_center(label, r, 20, color);
        }
    }

    pub(crate) fn loading_frame(&self) -> bool { self.panel_cache.loading }

    pub(crate) fn online_frame(&self) -> bool {
        self.panel_cache.active()
    }

    /// Between page updates only restore the old patch and draw the new pointer.
    /// No item building, font checks, layout, hashing, or full texture upload.
    pub(crate) fn update_online_pointer(&mut self, s: &MenyooState) -> bool {
        let cw = self.canvas.logical_w() as i32;
        let pointer = s.panel.pointer.filter(|&(x, y)| {
            !s.panel.native_cursor && s.cfg.mouse_support && !s.using_controller
                && (0..cw).contains(&x) && (0..1080).contains(&y)
        });
        if !self.panel_cache.update_pointer(&mut self.canvas, pointer) {
            return false;
        }
        self.record_pointer_rects();
        true
    }

    fn record_pointer_rects(&mut self) {
        self.last_upload_rect = self.canvas.dirty_rect;
        self.last_upload_rects.clear();
        self.last_upload_rects.extend_from_slice(&self.canvas.dirty_rects);
    }

    pub(super) fn draw_online_menu(&mut self, s: &MenyooState, items: &[MenuItem], phase: f32) {
        self.draw_online_view(s, items, phase, &crate::coop::hud_snapshot());
    }

    fn panel_header(
        &mut self, s: &MenyooState, g: &Layout, c: &Copybook, page: usize,
        pointer: Option<(i32, i32)>, hud: &crate::coop::CoopHudSnapshot,
    ) {
        // Cover every physical pixel, even at non-integer DPI where the mapped
        // right edge may otherwise be a pixel short on unusual aspect ratios.
        self.canvas.pixels.fill(pack_premul(BG.r, BG.g, BG.b, 255));
        self.canvas
            .mark_dirty_phys(0, 0, self.canvas.phys_w as i32, self.canvas.phys_h as i32);
        self.panel_rail(s, g, c, page, pointer);
        self.panel_close(g.close, pointer.is_some_and(|p| g.close.hit(p)));
        self.canvas.fill_rounded_gradient(
            g.list,
            52,
            g.width,
            114,
            17.,
            17.,
            17.,
            17.,
            rgb(23, 47, 70),
            BG,
            true,
        );
        let title = c.tabs[page];
        self.panel_text(title, g.list + 32, 109, g.width - 302, 39, true, INK);
        let (status, dot) = if hud.active {
            let count = format!("  —  {}/{}", hud.player_count, hud.max_players);
            let name = if hud.lobby_name.is_empty() {
                c.tabs[4]
            } else {
                &hud.lobby_name
            };
            let count_width = self.text.measure(&count, REG, 18, false).0;
            let name = fit_text_ellipsis(
                &mut self.text,
                name,
                REG,
                18,
                false,
                (211 - count_width).max(0),
            );
            (format!("{name}{count}"), GREEN)
        } else {
            (tr("Offline").into_owned(), SUB)
        };
        let status = fit_text_ellipsis(&mut self.text, &status, REG, 18, false, 211);
        let tw = self.text.measure(&status, REG, 18, false).0;
        let tx = g.list + g.width - 26 - tw;
        self.canvas.fill_circle((tx - 17) as f32, 109., 5., dot);
        self.panel_text(&status, tx, 109, 220, 18, false, SUB);
    }

    #[allow(clippy::too_many_arguments)]
    fn panel_list(
        &mut self, s: &MenyooState, items: &[MenuItem], rows: &[(usize, Rect)],
        sel: usize, g: &Layout, c: &Copybook, page: usize, active: bool,
    ) {
        for &(i, r) in rows {
            if page == 2
                && s.coop_selected_peer_id.is_some()
                && items[i].is_break
                && i == 0
                && items[i].label != "---Quick Travel---"
            {
                self.panel_text(
                    items[i].label.trim_matches('-'),
                    r.0,
                    r.cy(),
                    r.2,
                    22,
                    true,
                    INK,
                );
                continue;
            }
            if page == 0 && active && items[i].is_break && i == 0 {
                self.panel_text(
                    &crate::i18n::to_ui_uppercase(c.tabs[4]),
                    r.0,
                    r.cy(),
                    r.2,
                    17,
                    true,
                    SUB,
                );
                continue;
            }
            if group_before(&items[i]) {
                let join = items[i].action == Action::CoopJoinSmartOrPrompt;
                let label = match (s.cfg.language.starts_with("ru"), join) {
                    (true, true) => "Подключиться",
                    (true, false) => "Управление",
                    (_, true) => c.join,
                    (_, false) => c.settings,
                };
                self.panel_text(
                    &crate::i18n::to_ui_uppercase(label),
                    r.0,
                    r.1 - 25,
                    r.2,
                    17,
                    true,
                    SUB,
                );
            }
            self.panel_row(s, &items[i], r, i == sel, c, page)
        }
        if rows.len() < items.len() && !rows.is_empty() {
            let x = g.list + g.width + 16;
            let h = (770 * rows.len() / items.len()).max(24) as i32;
            let top = 196 + (770 - h) * rows[0].0 as i32 / (items.len() - rows.len()) as i32;
            self.panel_fill(Rect(x, 196, 4, 770), 2., RAIL);
            self.panel_fill(Rect(x, top, 4, h), 2., SUB);
        }
    }

    fn draw_online_view(
        &mut self,
        s: &MenyooState,
        items: &[MenuItem],
        phase: f32,
        hud: &crate::coop::CoopHudSnapshot,
    ) {
        let cw = self.canvas.logical_w() as i32;
        self.panel_cache.loading = false;
        let g = Layout::new(cw);
        let c = copybook(&s.cfg.language);
        let page = page_idx(s.current_sub);
        let mouse = s
            .panel
            .pointer
            .filter(|_| s.cfg.mouse_support && !s.using_controller);
        let modal = s.text_prompt.is_some() || s.pending_confirm.is_some();
        let mouse = mouse.filter(|&(x, y)| x >= 0 && y >= 0 && x < cw && y < 1080);
        let pointer = if modal { None } else { mouse };
        let quick = if page == 0 {
            s.online_quick_items()
        } else {
            Vec::new()
        };
        let key = cache::surface_key(s, items, &quick, &g, mouse, hud, phase);
        let software = mouse.filter(|_| !s.panel.native_cursor);
        let sel = resolve_effective_op(items, s.current_op);
        let now = Instant::now();
        let notices = notices::signature(s, now);
        let update = self.panel_cache.notices != notices;
        self.panel_cache.notices = notices;
        let same_page = self.panel_cache.key == Some(key);
        let old = self.panel_cache.selection;
        if same_page && old.is_some_and(|(op, _)| op == sel) {
            if update && !modal && !s.toasts.is_empty() {
                self.panel_cache.reuse(&mut self.canvas, key, None);
                self.canvas.fill_rect(g.info - 2, 718, g.detail_width + 4, 253, BG);
                self.notice_rail(s, now, g.info + g.detail_width, 928, g.detail_width, true);
                self.panel_cache.draw_cursor(&mut self.canvas, software);
                self.canvas.commit_dirty_region();
            } else {
                self.panel_cache.reuse(&mut self.canvas, key, software);
            }
            // Keep the full page footprint for the first frame after closing.
            self.record_pointer_rects();
            return;
        }
        let rows = g.rows(items, sel, s.panel.first);
        let first = rows.first().map_or(0, |row| row.0);
        let previous = old.map_or(sel, |(op, _)| op);
        // Only selection changed: keep the header, tabs, other rows and quick controls.
        // Never patch through a modal or an independently hovered help target.
        let partial = same_page && !modal && previous != sel
            && old.is_some_and(|(_, start)| start == first)
            && pointer.is_none_or(|p| Rect(g.list, 196, g.width, 774).hit(p))
            && [previous, sel].iter().all(|op| rows.iter().any(|(i, _)| i == op && !items[*i].is_break));
        self.panel_cache.selection = Some((sel, first));
        if !partial {
            self.panel_cache.key = None;
        }
        // Restore the old cursor before touching the pixels beneath it.
        self.panel_cache.reuse(&mut self.canvas, key, None);
        if partial {
            for &(i, r) in &rows {
                if i == previous || i == sel {
                    self.canvas.fill_rect(r.0 - 2, r.1 - 2, r.2 + 4, r.3 + 4, BG);
                    self.panel_row(s, &items[i], r, i == sel, &c, page);
                    self.canvas.commit_dirty_region();
                }
            }
            let top = if page == 0 { 465 } else { 90 };
            self.canvas.fill_rect(g.info - 4, top, g.detail_width + 8, 970 - top, BG);
            self.canvas.commit_dirty_region();
            self.canvas.fill_rect(g.list - 4, 973, g.info + g.detail_width - g.list + 8, 107, BG);
            self.canvas.commit_dirty_region();
        } else {
            self.panel_header(s, &g, &c, page, pointer, hud);
            self.panel_list(s, items, &rows, sel, &g, &c, page, hud.active);
        }
        let current = items.get(sel);
        let mut help = current;
        if page == 0 && !partial {
            self.panel_text(
                &crate::i18n::to_ui_uppercase(&tr("Session Options")),
                g.info,
                109,
                g.detail_width - 60,
                18,
                true,
                INK,
            );
            for (idx, item) in quick.iter().enumerate() {
                let r = g.quick(idx);
                let hot = s.panel.hover_controls && pointer.is_some_and(|p| r.hit(p));
                if hot {
                    help = Some(item)
                }
                self.panel_row(s, item, r, hot, &c, 4);
            }
        }
        let rail_help = pointer.and_then(|p| s.panel_hover_hint(&g, p));
        if let Some(it) = rail_help.as_ref().or(help) {
            self.panel_guide(s, &g, &c, it);
        }

        self.canvas.commit_dirty_region();
        let footer_w = g.info + g.detail_width - g.list;
        self.canvas.fill_rect(g.list, 975, footer_w, 1, LINE);
        if s.cfg.show_instructional && !modal {
            let mut x = g.list;
            if current.is_some_and(|it| {
                matches!(
                    it.right,
                    ItemRight::Slider {
                        adjustable: true,
                        ..
                    }
                )
            }) {
                let r = Rect(x, 1000, 72, 36);
                self.panel_fill(r, 8., LIT);
                self.panel_arrow(x + 21, r.cy(), true, INK);
                self.panel_arrow(x + 51, r.cy(), false, INK);
                x += 84;
                x += self.panel_text(c.edit, x, 1018, 240, 19, false, SUB) + 32;
            } else if current.is_some_and(|it| it.action != Action::None) {
                x += self.panel_key(s, x, 1018, false) + 12;
                x += self.panel_text(c.select, x, 1018, 240, 19, false, SUB) + 32;
            }
            x += self.panel_key(s, x, 1018, true) + 12;
            x += self.panel_text(&tr("Back"), x, 1018, 240, 19, false, SUB) + 28;
            if s.using_controller {
                let hint = match (state_use_playstation_glyphs(s), s.cfg.language.starts_with("ru")) {
                    (true, true) => "L1 / R1   Вкладки     Квадрат   Имя",
                    (true, false) => "L1 / R1   Tabs     Square   Name",
                    (false, true) => "LB / RB   Вкладки     X   Имя",
                    (false, false) => "LB / RB   Tabs     X   Name",
                };
                let space = g.info + g.detail_width - x - 110;
                if space > 100 {
                    self.panel_text(hint, x, 1018, space, 18, false, SUB);
                }
            }
        }
        let n = items.iter().filter(|v| !v.is_break).count();
        let idx = items.iter().take(sel + 1).filter(|v| !v.is_break).count();
        self.panel_center(
            &format!("{idx}  /  {n}"),
            Rect(g.info + g.detail_width - 97, 998, 97, 40),
            16,
            SUB,
        );

        self.canvas.commit_dirty_region();
        if !s.toasts.is_empty() {
            self.notice_rail(s, now, g.info + g.detail_width, 928, g.detail_width, true);
        }
        if modal {
            self.panel_modal(s, current, &c, &g, mouse, phase);
            if s.using_controller && s.text_prompt.is_some() {
                self.pad_keyboard(s);
            }
        }
        self.canvas.commit_dirty_region();
        self.panel_cache.draw_cursor(&mut self.canvas, software);
        if partial {
            self.canvas.commit_dirty_region();
            self.record_pointer_rects();
        } else {
            self.finish_frame(self.prev_dirty_rect);
        }
    }
}
