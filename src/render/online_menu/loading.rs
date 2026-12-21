use super::*;
use crate::{
    coop::loading::{Stage, View},
    menu::online_panel::cancel_join,
};
use std::hash::{DefaultHasher, Hash, Hasher};

impl MenyooRenderer {
    pub(in crate::render) fn draw_loading(&mut self, s: &MenyooState, v: &View) {
        let w = self.canvas.logical_w() as i32;
        let ru = s.cfg.language.starts_with("ru");
        let button = cancel_join(w);
        let mouse = s
            .panel
            .pointer
            .filter(|_| s.cfg.mouse_support && !s.using_controller);
        let hover = mouse.is_some_and(|p| button.hit(p));
        let cursor = mouse.filter(|_| !s.panel.native_cursor);
        let mut h = DefaultHasher::new();
        (
            "world",
            v,
            ru,
            hover,
            s.using_controller,
            w,
            self.canvas.phys_h,
        )
            .hash(&mut h);
        let key = h.finish();
        if self.panel_cache.key == Some(key) {
            self.panel_cache.reuse(&mut self.canvas, key, cursor);
            self.record_pointer_rects();
            return;
        }
        let partial = self.panel_cache.loading;
        self.panel_cache.loading = true;
        self.panel_cache.selection = None;
        // Restore the pointer before repainting the central band.
        if partial && let Some(old) = self.panel_cache.key {
            self.panel_cache.reuse(&mut self.canvas, old, None);
            self.panel_cache.key = Some(key);
        } else {
            self.panel_cache.reuse(&mut self.canvas, key, None);
        }
        let (pw, ph) = (self.canvas.phys_w, self.canvas.phys_h);
        let (l, t, r, b) = if partial {
            let half = (ph * 480 / 1080).min(pw / 2);
            (
                pw / 2 - half,
                ph * 324 / 1080,
                pw / 2 + half,
                ph * 806 / 1080,
            )
        } else {
            (0, 0, pw, ph)
        };
        for y in t..b {
            let fade = ph.saturating_sub(y * 2) as u32;
            let col = 0xff000000
                | ((2 * fade / ph as u32) << 16)
                | ((21 * fade / ph as u32) << 8)
                | (47 * fade / ph as u32);
            self.canvas.pixels[y * pw + l..y * pw + r].fill(col);
        }
        self.canvas
            .mark_dirty_phys(l as i32, t as i32, r as i32, b as i32);
        let width = (w - 60).clamp(240, 810);
        let x = (w - width) / 2;
        let server = if ru { "Сервер" } else { "Server" };
        let count = if v.max >= 2 {
            format!(" {}/{}", v.players, v.max)
        } else {
            String::new()
        };
        let ping = online::ping_text(v.ping, if ru { "мс" } else { "ms" });
        let badge = 126;
        let latency = self.text.measure_volatile(&ping, REG, 16, true).0 + 14;
        let max_meta = (width - badge - latency - 24).max(10);
        let fixed = self
            .text
            .measure(&format!("{server} {count}"), BOLD, 18, true)
            .0;
        let name = fit_text_ellipsis(
            &mut self.text,
            if v.name.is_empty() { "…" } else { &v.name },
            BOLD,
            18,
            true,
            (max_meta - fixed - 8).max(10),
        );
        let meta = format!("{server} {name}{count}");
        let meta_w = self.text.measure(&meta, BOLD, 18, true).0.min(max_meta);
        let left = (w - badge - latency - 24 - meta_w) / 2;
        let a = Rect(left, 360, badge, 32);
        self.panel_fill(a, 15., rgb(24, 128, 255));
        self.panel_center("GTA VI online", a, 17, rgb(0, 8, 19));
        self.panel_text(&meta, left + badge + 12, 376, meta_w, 18, true, INK);
        self.ping_chip(
            &ping,
            left + badge + meta_w + 24,
            376,
            16,
            latency,
            online::accent(v.ping),
        );
        let title = if ru {
            "Загрузка мира"
        } else {
            "Loading world"
        };
        let title_size = (96 * width / self.text.measure(title, BOLD, 96, true).0.max(1)).min(96);
        self.line_text(title, x, 442, width, title_size, BOLD, true, INK, true);
        let phase = match (v.stage, ru) {
            (Stage::Engine, true) => "Ожидание персонажа…",
            (Stage::Streaming, true) => "Загрузка локации…",
            (Stage::Characters, true) => "Синхронизация персонажей…",
            (Stage::Vehicles, true) => "Загрузка транспорта хоста…",
            (Stage::Confirm, true) => "Ожидание подтверждения хоста…",
            (Stage::Connect, true) => "Подключение к сессии…",
            (Stage::Host, true) => "Получение данных хоста…",
            (Stage::Position, true) => "Перемещение к хосту…",
            (Stage::Traffic, true) => "Синхронизация NPC и транспорта…",
            (Stage::Apply, true) => "Применение состояния мира…",
            (Stage::Ready, true) => "Мир готов",
            (Stage::Engine, false) => "Waiting for your character…",
            (Stage::Streaming, false) => "Streaming the area…",
            (Stage::Characters, false) => "Syncing characters…",
            (Stage::Vehicles, false) => "Loading host vehicle…",
            (Stage::Confirm, false) => "Waiting for host confirmation…",
            (Stage::Connect, false) => "Connecting to session…",
            (Stage::Host, false) => "Waiting for the host…",
            (Stage::Position, false) => "Moving to the host…",
            (Stage::Traffic, false) => "Syncing NPCs and traffic…",
            (Stage::Apply, false) => "Applying world state…",
            (Stage::Ready, false) => "World ready",
        };
        self.line_text(
            phase,
            x,
            535,
            width,
            34,
            REG,
            false,
            rgb(208, 209, 211),
            true,
        );
        let track = width - 102;
        self.canvas
            .fill_rounded_rect(x, 616, track, 24, 12., rgb(5, 16, 32));
        let filled = (track * i32::from(v.percent.min(100)) / 100).clamp(0, track);
        if filled > 0 {
            self.canvas.fill_rounded_gradient(
                x,
                616,
                filled.max(24),
                24,
                12.,
                12.,
                12.,
                12.,
                rgb(10, 95, 232),
                rgb(23, 140, 255),
                true,
            );
        }
        self.line_text(
            &format!("{}%", v.percent),
            x + track + 14,
            628,
            88,
            31,
            REG,
            false,
            INK,
            true,
        );
        let eta = match (v.seconds, ru) {
            _ if v.percent == 100 => String::new(),
            (Some(n), true) => format!("Осталось около {n} с"),
            (Some(n), false) => format!("About {n} s remaining"),
            (_, true) => "Оцениваем время загрузки…".into(),
            _ => "Estimating time remaining…".into(),
        };
        self.line_text(
            &eta,
            x,
            670,
            width,
            17,
            REG,
            false,
            rgb(159, 162, 171),
            true,
        );
        self.panel_fill(button, 13., if hover { LIT } else { TILE });
        self.panel_outline(button, 13., if hover { ACCENT } else { LINE });
        let key = if s.using_controller {
            if state_use_playstation_glyphs(s) {
                "○"
            } else {
                "B"
            }
        } else {
            "Esc"
        };
        let cap = Rect(button.0 + button.2 - 56, button.1 + 10, 44, 30);
        self.panel_center(
            if ru { "Отмена" } else { "Cancel" },
            Rect(button.0 + 5, button.1, button.2 - 62, button.3),
            19,
            INK,
        );
        self.panel_fill(
            cap,
            7.,
            if hover {
                rgb(155, 214, 255)
            } else {
                rgb(228, 236, 248)
            },
        );
        self.panel_center(key, cap, 16, rgb(13, 23, 37));
        self.panel_cache.draw_cursor(&mut self.canvas, cursor);
        if partial {
            self.canvas.commit_dirty_region();
            self.record_pointer_rects();
        } else {
            self.finish_frame(self.prev_dirty_rect);
        }
    }
}
