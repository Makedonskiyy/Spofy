//! Shared logical geometry for the fullscreen Online tab and its pointer input.
use super::*;

#[cfg(feature = "coop")]
pub(crate) fn cancel_join(width: i32) -> Rect {
    Rect(width / 2 - 80, 728, 160, 50)
}

pub const QUICK: [Action; 4] = [
    Action::OpenTextPrompt(TextPromptKind::CoopPlayerName),
    Action::OpenTextPrompt(TextPromptKind::CoopLobbyName),
    Action::CoopToggleLobbyPublic,
    Action::OpenTextPrompt(TextPromptKind::CoopRoomPassword),
];

pub const PAGES: [SubmenuId; 7] = [
    SubmenuId::CoopOnline,
    SubmenuId::CoopPublicLobbies,
    SubmenuId::CoopPlayers,
    SubmenuId::CoopParty,
    SubmenuId::CoopSessionSettings,
    SubmenuId::CoopHudChat,
    SubmenuId::CoopAdvancedNet,
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect(pub i32, pub i32, pub i32, pub i32);
impl Rect {
    pub fn hit(self, (x, y): (i32, i32)) -> bool {
        x >= self.0 && x < self.0 + self.2 && y >= self.1 && y < self.1 + self.3
    }
    pub fn cy(self) -> i32 {
        self.1 + self.3 / 2
    }
}

pub struct Layout {
    pub left: i32,
    pub rail: i32,
    pub list: i32,
    pub width: i32,
    pub info: i32,
    pub detail_width: i32,
    pub close: Rect,
    pub profile: Rect,
    pub back: Rect,
    pub dialog: Rect,
    pub cancel: Rect,
    pub submit: Rect,
    pub dismiss: Rect,
    pub eye: Rect,
}

pub fn group_before(it: &MenuItem) -> bool {
    matches!(
        it.action,
        Action::CoopJoinSmartOrPrompt | Action::OpenSub(SubmenuId::CoopPlayers)
    )
}
const GROUP_GAP: i32 = 52;

impl Layout {
    pub fn new(w: i32) -> Self {
        // Keep the content together even on 32:9. The backdrop spans the entire surface.
        let span = w.min(2304);
        let left = (w - span) / 2;
        let rail = left + 360;
        let list = rail + 48;
        let detail_width = (span * 32 / 100).min(680);
        let info = left + span - 48 - detail_width;
        let width = info - list - 48;
        let dx = w / 2 - 350;
        Self {
            left,
            rail,
            list,
            width,
            info,
            detail_width,
            close: Rect(w - 76, 24, 48, 48),
            profile: Rect(left + 20, 967, 320, 78),
            back: Rect(left + 20, 16, 320, 58),
            dialog: Rect(dx, 338, 700, 404),
            cancel: Rect(dx + 40, 642, 300, 62),
            submit: Rect(dx + 360, 642, 300, 62),
            dismiss: Rect(dx + 636, 354, 48, 48),
            eye: Rect(dx + 602, 476, 54, 60),
        }
    }
    pub fn quick(&self, n: usize) -> Rect {
        Rect(self.info, 157 + 78 * n as i32, self.detail_width, 66)
    }
    pub fn tab(&self, n: usize) -> Rect {
        Rect(
            self.left + 20,
            226 + 86 * n as i32 + if n >= 4 { 68 } else { 0 },
            320,
            80,
        )
    }
    pub fn row(&self, y: i32) -> Rect {
        Rect(self.list, y, self.width, 68)
    }
    // Only the hovered control changes appearance. List selection is tracked separately.
    fn hover(&self, point: Option<(i32, i32)>, modal: bool, home: bool) -> Option<Rect> {
        let p = point?;
        if modal {
            return [self.cancel, self.submit, self.eye, self.dismiss]
                .into_iter()
                .find(|r| r.hit(p));
        }
        [self.close, self.back, self.profile]
            .into_iter()
            .chain((0..PAGES.len()).map(|i| self.tab(i)))
            .chain((0..if home { QUICK.len() } else { 0 }).map(|i| self.quick(i)))
            .find(|r| r.hit(p))
    }
    pub fn adjust(&self, x: i32) -> i32 {
        if x >= self.list + self.width - 59 {
            1
        } else if x >= self.list + self.width - 244 && x < self.list + self.width - 190 {
            -1
        } else {
            0
        }
    }
    pub fn rows(&self, items: &[MenuItem], selected: usize, first: usize) -> Vec<(usize, Rect)> {
        let start = first.min(selected);
        let height = |i: usize| {
            if items[i].is_break {
                46
            } else if group_before(&items[i]) {
                78 + GROUP_GAP
            } else {
                78
            }
        };
        let mut start = start;
        if start > 0 && items.get(start - 1).is_some_and(|it| it.is_break) {
            start -= 1;
        }
        if selected >= items.len() {
            return Vec::new();
        }
        let mut used = (start..=selected).map(height).sum::<i32>();
        while used > 774 {
            used -= height(start);
            start += 1;
        }
        let mut rows = Vec::with_capacity(14);
        let mut y = 196;
        for i in start..items.len() {
            if y + height(i) > 970 {
                break;
            }
            rows.push((
                i,
                if items[i].is_break {
                    Rect(self.list, y, self.width, 38)
                } else {
                    self.row(y + height(i) - 78)
                },
            ));
            y += height(i);
        }
        rows
    }
}

#[derive(Default)]
pub struct Panel {
    pub keys: PadKeys,
    pub first: usize,
    pub reveal: bool,
    pub pointer: Option<(i32, i32)>,
    pub hover_controls: bool,
    pub native_cursor: bool,
    pub interactive: bool,
    pub(crate) hovered_row: Option<(SubmenuId, usize, usize, Rect)>,
}

#[derive(Default, Hash)]
pub struct PadKeys {
    page: usize,
    pub index: usize,
}

impl PadKeys {
    // Five rows of ten. Both Latin pages include the full room-code alphabet.
    const SETS: [&'static str; 5] = [
        "1234567890QWERTYUIOPASDFGHJKL:ZXCVBNM-_. @/+,!?;()",
        "1234567890qwertyuiopasdfghjkl:zxcvbnm-_. @/+,!?;()",
        "1234567890ЙЦУКЕНГШЩЗФЫВАПРОЛДЖЯЧСМИТЬБЮЭ ХЪЁ-.,!?:",
        "1234567890йцукенгшщзфывапролджячсмитьбюэ хъё-.,!?:",
        "1234567890!@#$%^&*()[]{}<>/\\|~:;.,+-=_?` \"'@#%&*()",
    ];

    pub fn symbols(&self) -> &'static str {
        Self::SETS[self.page]
    }

    fn navigate(&mut self, edges: u32) {
        let row = self.index / 10;
        let col = self.index % 10;
        match edges {
            0x40 => self.index = (row + 4) % 5 * 10 + col,
            0x80 => self.index = (row + 1) % 5 * 10 + col,
            0x100 => self.index = row * 10 + (col + 9) % 10,
            0x200 => self.index = row * 10 + (col + 1) % 10,
            0x400 => self.page = (self.page + Self::SETS.len() - 1) % Self::SETS.len(),
            0x800 => self.page = (self.page + 1) % Self::SETS.len(),
            _ => {}
        }
    }
}
pub fn destructive(action: Action) -> bool {
    matches!(
        action,
        Action::CoopLeaveLobby
            | Action::CoopBanPeer(_)
            | Action::CoopKickPeer(_)
            | Action::CoopClearRecentRelays
    )
}
pub fn secret(kind: TextPromptKind, body: &str) -> bool {
    matches!(
        kind,
        TextPromptKind::CoopRoomPassword | TextPromptKind::CoopJoinPassword
    ) || (kind == TextPromptKind::CoopRoomCode && body.contains(':'))
}
impl MenyooState {
    pub fn online_open(&self) -> bool {
        self.is_open && !self.driver_focused() && PAGES.contains(&self.current_sub)
    }
    pub fn overlay_aspect_safe(&self) -> bool {
        self.cfg.aspect_safe_ui && !self.online_open() && !crate::coop::loading::visible()
    }
    pub fn online_quick_items(&self) -> Vec<MenuItem> {
        #[cfg(feature = "coop")]
        {
            QUICK
                .iter()
                .copied()
                .map(|action| self.quick_setting(action))
                .collect()
        }
        #[cfg(not(feature = "coop"))]
        {
            Vec::new()
        }
    }
    pub fn panel_items(&self) -> Vec<MenuItem> {
        self.build_items_for(self.current_sub)
    }

    pub(super) fn panel_scroll(&mut self, items: &[MenuItem]) {
        if !self.online_open() {
            return;
        }
        self.panel.hover_controls = false;
        self.panel.hovered_row = None;
        self.panel.interactive = true;
        let rows = Layout::new(crate::render::active_logical_canvas_w() as i32).rows(
            items,
            resolve_effective_op(items, self.current_op),
            self.panel.first,
        );
        self.panel.first = rows.first().map_or(0, |r| r.0);
    }

    pub fn panel_hover_hint(&self, g: &Layout, point: (i32, i32)) -> Option<MenuItem> {
        if !self.panel.hover_controls {
            return None;
        }
        if g.profile.hit(point) {
            return self.online_quick_items().into_iter().next();
        }
        let idx = (0..PAGES.len()).find(|i| g.tab(*i).hit(point))?;
        let sub = PAGES[idx];
        if idx == 0 {
            return Some(MenuItem::submenu(
                "Online",
                sub,
                "Host or join Co-Op rooms with shared world sync, lobbies, chat & party modes.",
                true,
            ));
        }
        let parent = if matches!(idx, 1 | 2 | 4) {
            PAGES[0]
        } else {
            PAGES[4]
        };
        self.build_items_for(parent)
            .into_iter()
            .find(|it| it.action == Action::OpenSub(sub))
    }

    pub(super) fn pad_tab(&mut self, delta: i32) {
        let Some(i) = PAGES.iter().position(|&p| p == self.current_sub) else { return };
        let next = (i as i32 + delta.signum()).rem_euclid(PAGES.len() as i32);
        self.pending_confirm = None;
        self.using_controller = true;
        self.panel.hover_controls = false;
        self.panel.interactive = true;
        self.panel_page(PAGES[next as usize]);
    }

    pub(crate) fn pad_text(&mut self, edges: u32) {
        self.using_controller = true;
        self.dirty = true;
        match edges {
            0x04 => {
                let key = self.panel.keys.symbols().chars().nth(self.panel.keys.index);
                self.handle_text_input(key, false, false, false);
            }
            0x10 => self.handle_text_input(None, true, false, false),
            0x20 => self.handle_text_input(None, false, true, false),
            _ => self.panel.keys.navigate(edges),
        }
    }

    fn panel_page(&mut self, page: SubmenuId) {
        if self.current_sub == page && self.coop_selected_peer_id.is_none() {
            return;
        }
        let old = self.current_sub;
        let old_op = self.current_op;
        let root = self
            .stack
            .iter()
            .find(|(s, _)| *s == SubmenuId::CoopOnline)
            .map_or(0, |(_, i)| *i);
        while self.stack.last().is_some_and(|(s, _)| PAGES.contains(s)) {
            self.stack.pop();
        }
        if Self::is_coop_lan_poll_sub(old) && !Self::is_coop_lan_poll_sub(page) {
            crate::coop::stop_lan_discovery();
            self.coop_lan_last_poll = None;
        }
        let base = self.stack.len();
        self.enter_sub(page);
        self.stack.truncate(base);
        if page != SubmenuId::CoopOnline {
            self.stack.push((
                SubmenuId::CoopOnline,
                if old == SubmenuId::CoopOnline {
                    old_op
                } else {
                    root
                },
            ));
        }
        self.dirty = true;
    }

    pub(super) fn panel_mouse(&mut self, point: (i32, i32), click: bool, back: bool, wheel: i32) {
        let g = Layout::new(crate::render::active_logical_canvas_w() as i32);
        let modal = self.text_prompt.is_some() || self.pending_confirm.is_some();
        let home = self.current_sub == SubmenuId::CoopOnline;
        let before = g.hover(self.panel.pointer, modal, home);
        let after = g.hover(Some(point), modal, home);
        let moved = self.panel.pointer != Some(point);
        // Keep motion independent from page refresh, even on a hidden OS cursor.
        let changed = click
            || back
            || wheel != 0
            || self.using_controller
            || before != after
            || (moved && !self.panel.hover_controls && after.is_some());
        self.dirty |= changed;
        self.panel.interactive |= changed;
        self.panel.pointer = Some(point);
        if moved {
            self.panel.hover_controls = true;
        }
        self.using_controller = false;
        if back {
            self.nav_back(false);
            return;
        }
        if self.text_prompt.is_some() || self.pending_confirm.is_some() {
            if !click {
                return;
            }
            if g.cancel.hit(point) || g.dismiss.hit(point) {
                self.nav_back(false)
            } else if g.submit.hit(point) {
                if self.text_prompt.is_some() {
                    self.handle_text_input(None, false, true, false)
                } else {
                    self.nav_select(false)
                }
            } else if g.eye.hit(point)
                && self
                    .text_prompt
                    .as_ref()
                    .is_some_and(|p| secret(p.kind, &p.buffer))
            {
                self.panel.reveal = !self.panel.reveal;
            }
            return;
        }
        if wheel != 0 {
            if wheel > 0 {
                self.nav_up(false)
            } else {
                self.nav_down(false)
            }
            return;
        }
        if click {
            if g.close.hit(point) {
                self.close_menu();
                return;
            }
            if g.back.hit(point) {
                self.nav_back(false);
                return;
            }
            if g.profile.hit(point) {
                self.open_text_prompt(TextPromptKind::CoopPlayerName);
                return;
            }
            if self.current_sub == SubmenuId::CoopOnline {
                for (i, action) in QUICK.iter().enumerate() {
                    if g.quick(i).hit(point) {
                        self.execute(*action, 0);
                        self.dirty = true;
                        return;
                    }
                }
            }
            for (i, page) in PAGES.iter().enumerate() {
                if g.tab(i).hit(point) {
                    self.panel.hover_controls = false;
                    self.panel_page(*page);
                    return;
                }
            }
        }
        if (!moved && !click) || !Rect(g.list, 196, g.width, 774).hit(point) {
            return;
        }
        // A click always resolves the current action again, including live player lists.
        if !self.dirty
            && !click
            && self
                .panel
                .hovered_row
                .is_some_and(|(sub, op, first, rect)| {
                    sub == self.current_sub
                        && op == self.current_op
                        && first == self.panel.first
                        && rect.0 == g.list
                        && rect.2 == g.width
                        && rect.hit(point)
                })
        {
            return;
        }
        let items = self.panel_items();
        let rows = g.rows(
            &items,
            resolve_effective_op(&items, self.current_op),
            self.panel.first,
        );
        if let Some((i, hit)) = rows
            .iter()
            .find(|(i, r)| !items[*i].is_break && r.hit(point))
        {
            if self.current_op != *i || self.panel.first != rows[0].0 {
                self.dirty = true;
                self.panel.interactive = true;
            }
            self.panel.first = rows[0].0;
            self.current_op = *i;
            self.panel.hovered_row = Some((self.current_sub, *i, self.panel.first, *hit));
            if click && !matches!(items[*i].action, Action::None) {
                let adjust = g.adjust(point.0);
                if adjust != 0
                    && matches!(
                        items[*i].right,
                        ItemRight::Slider {
                            adjustable: true,
                            ..
                        }
                    )
                {
                    self.nav_left_right(adjust, false)
                } else {
                    self.nav_select(false)
                }
            }
        }
    }
}
