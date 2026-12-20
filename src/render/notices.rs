//! Shared HUD and Online notification rail. No blur pass or backing bitmap.
use super::*;
use crate::menu::{FeedToast, VISIBLE_NOTICES};
use std::borrow::Cow;
use std::hash::{DefaultHasher, Hash, Hasher};

const TITLE: MenuFont = MenuFont::PlayerName;
const LABEL: MenuFont = MenuFont::HudText;

fn messages(lang: &str) -> [&'static str; 4] {
    match lang.split('-').next().unwrap_or("") {
        "ru" => [
            "(система)",
            "Вы подключились к сессии.",
            "Ошибка подключения к сессии.",
            "Подробнее в журнале",
        ],
        "fr" => [
            "(système)",
            "Session rejointe.",
            "Connexion impossible.",
            "Voir le journal",
        ],
        "es" => [
            "(sistema)",
            "Te uniste a la sesión.",
            "Error de conexión.",
            "Ver registro",
        ],
        "de" => [
            "(System)",
            "Sitzung beigetreten.",
            "Verbindung fehlgeschlagen.",
            "Siehe Protokoll",
        ],
        "pt" => [
            "(sistema)",
            "Você entrou na sessão.",
            "Falha na conexão.",
            "Veja o log",
        ],
        "it" => [
            "(sistema)",
            "Sessione avviata.",
            "Connessione non riuscita.",
            "Vedi registro",
        ],
        "tr" => [
            "(sistem)",
            "Oturuma katıldın.",
            "Bağlantı başarısız.",
            "Günlüğe bak",
        ],
        "zh" if lang.ends_with("TW") => ["(系統)", "已加入連線。", "連線失敗。", "請查看記錄"],
        "zh" => ["(系统)", "已加入会话。", "连接失败。", "请查看日志"],
        _ => [
            "(system)",
            "Joined the session.",
            "Could not join the session.",
            "See log",
        ],
    }
}

pub(super) fn signature(state: &MenyooState, now: Instant) -> u64 {
    let mut h = DefaultHasher::new();
    for t in state.toasts.iter().take(VISIBLE_NOTICES) {
        (
            t.created_at,
            (t.alpha(now) * 255.) as u8,
            &t.body,
            &t.sender,
            &t.subtitle,
        )
            .hash(&mut h);
    }
    h.finish()
}

fn color(c: Rgba, a: f32) -> Rgba {
    Rgba::new(c.r, c.g, c.b, (c.a as f32 * a) as u8)
}

fn content<'a>(t: &'a FeedToast, words: &[&'static str; 4]) -> (Cow<'a, str>, &'static str, Rgba) {
    let info = Rgba::new(19, 113, 255, 255);
    let red = Rgba::new(246, 40, 47, 255);
    if t.join_error() {
        return (
            Cow::Borrowed(words[2]),
            if crate::proxy_log_enabled() {
                words[3]
            } else {
                ""
            },
            red,
        );
    }
    if matches!(t.sender.as_str(), "Joined Room" | "Joined Lobby")
        || t.body.starts_with("Connected to ")
    {
        return (Cow::Borrowed(words[1]), "", info);
    }
    let accent = if [&t.sender, &t.subtitle, &t.body].iter().any(|s| {
        [
            "Failed",
            "failed",
            "Error",
            "Invalid",
            "Denied",
            "Disconnected",
            "Unavailable",
            "Timed out",
            "Ошибка",
        ]
        .iter()
        .any(|w| s.contains(w))
    }) {
        red
    } else {
        info
    };
    let raw = if !t.body.trim().is_empty() {
        &t.body
    } else if !t.subtitle.is_empty() {
        &t.subtitle
    } else {
        &t.sender
    };
    let label = crate::i18n::tr(raw.trim());
    let label = if label.contains(['\n', '\r', '\t']) {
        Cow::Owned(label.split_whitespace().collect::<Vec<_>>().join(" "))
    } else {
        label
    };
    (label, "", accent)
}

impl MenyooRenderer {
    pub(super) fn draw_toasts(&mut self, state: &MenyooState, now: Instant) {
        let cw = self.canvas.logical_w() as i32;
        let mut right = cw - 32;
        let mut width = 650;
        if state.is_open {
            let m = menu_panel_metrics_for_width(&state.cfg, 0, false, cw as usize);
            if m.menu_x + m.menu_w > right - width {
                right = m.menu_x - 20;
                width = width.min(right - 24);
            }
        }
        let bottom = if state.speedo_should_draw() { 785 } else { 970 };
        self.notice_rail(state, now, right, bottom, width, false);
    }

    pub(super) fn notice_rail(
        &mut self,
        state: &MenyooState,
        now: Instant,
        right: i32,
        bottom: i32,
        width: i32,
        compact: bool,
    ) {
        let words = messages(&state.cfg.language);
        let (height, gap, pad, px, dot) = if compact {
            (32, 6, 11, 15, 4)
        } else {
            (38, 7, 13, 16, 4)
        };
        let mut visible = state.toasts.iter().take(VISIBLE_NOTICES).rev().peekable();
        // Slide the rail as one piece. Fixed pitch prevents overlapping pills
        // during both a simultaneous burst and a single FIFO replacement.
        let shift = visible.peek().map_or(0., |t| {
            (t.remaining_height(now) - t.alpha(now)) * (height + gap) as f32
        });
        let mut y = bottom as f32 + shift;
        // Anchor new messages at the bottom. The oldest leaves at the top.
        for t in visible {
            let a = t.alpha(now);
            let exiting = t.remaining_height(now) < 1.;
            let cy = y.round() as i32 - height / 2;
            y -= (height + gap) as f32;
            if a <= 0.003 {
                continue;
            }
            let (body, detail, accent) = content(t, &words);
            let tag = words[0];
            let mut size = px;
            let tag_w = self.text.measure(tag, LABEL, px - 1, true).0;
            let inset = pad * 2 + dot * 2 + 17 + tag_w;
            let max = width - inset;
            if max < 24 {
                continue;
            }
            while size > px - 1 && self.text.measure(&body, TITLE, size, true).0 > max {
                size -= 1;
            }
            let text = if self.text.measure(&body, TITLE, size, true).0 > max {
                Cow::Owned(fit_text_ellipsis(
                    &mut self.text,
                    &body,
                    TITLE,
                    size,
                    true,
                    max,
                ))
            } else {
                body
            };
            let tw = self.text.measure(&text, TITLE, size, true).0;
            let dw = if detail.is_empty() {
                0
            } else {
                self.text.measure(detail, LABEL, size - 1, false).0 + 8
            };
            let dw = if tw + dw <= max { dw } else { 0 };
            let w = inset + tw + dw;
            let x = right - w + if exiting { ((1. - a) * 14.) as i32 } else { 0 };
            let top = cy - height / 2;
            let r = height as f32 / 2.;
            self.canvas
                .fill_rounded_rect(x, top, w, height, r, color(Rgba::new(4, 4, 5, 218), a));
            self.canvas.stroke_rounded_rect(
                x,
                top,
                w,
                height,
                r,
                r,
                r,
                r,
                1.,
                color(accent, a * 0.24),
            );
            self.canvas.fill_circle(
                (x + pad + dot) as f32,
                cy as f32,
                dot as f32,
                color(accent, a),
            );
            let mut left = x + pad + 2 * dot + 9;
            for (s, font, sz, bold, opacity, step) in [
                (tag, LABEL, px - 1, true, 194, tag_w + 8),
                (text.as_ref(), TITLE, size, true, 255, tw + 8),
                (
                    if dw > 0 { detail } else { "" },
                    LABEL,
                    size - 1,
                    false,
                    155,
                    0,
                ),
            ] {
                if s.is_empty() {
                    continue;
                }
                let h = self.text.measure(s, font, sz, bold).1;
                self.text.draw(
                    &mut self.canvas,
                    s,
                    left,
                    cy - h / 2,
                    font,
                    sz,
                    bold,
                    color(Rgba::new(255, 255, 255, opacity), a),
                    None,
                );
                left += step;
            }
            self.canvas.commit_dirty_region();
        }
    }
}
