//! Shared HUD and Online notification rail. No blur pass or backing bitmap.
use super::*;
use crate::menu::{FeedToast, VISIBLE_NOTICES};
use std::borrow::Cow;
use std::hash::{DefaultHasher, Hash, Hasher};

const TITLE: MenuFont = MenuFont::PlayerName;
fn messages(lang: &str) -> [&'static str; 2] {
    match lang.split('-').next().unwrap_or("") {
        "ru" => ["Вы в сессии", "Не удалось подключиться"],
        "fr" => ["Session rejointe", "Connexion impossible"],
        "es" => ["Te uniste a la sesión", "Error de conexión"],
        "de" => ["Sitzung beigetreten", "Verbindung fehlgeschlagen"],
        "pt" => ["Você entrou na sessão", "Falha na conexão"],
        "it" => ["Sessione avviata", "Connessione non riuscita"],
        "tr" => ["Oturuma katıldın", "Bağlantı başarısız"],
        "zh" if lang.ends_with("TW") => ["已加入連線", "連線失敗"],
        "zh" => ["已加入会话", "连接失败"],
        _ => ["Joined the session", "Could not connect"],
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

fn content<'a>(t: &'a FeedToast, words: &[&'static str; 2]) -> (Cow<'a, str>, Rgba) {
    let info = Rgba::new(19, 113, 255, 255);
    let red = Rgba::new(246, 40, 47, 255);
    if t.join_error() {
        return (Cow::Borrowed(words[1]), red);
    }
    if matches!(t.sender.as_str(), "Joined Room" | "Joined Lobby")
        || t.body.starts_with("Connected to ")
    {
        return (Cow::Borrowed(words[0]), info);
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
    let mut label = label;
    // Keep the result on screen. Long explanations remain available in the log.
    if label.len() > 64 {
        if let Some((head, _)) = label
            .split_once(". ")
            .filter(|(s, _)| s.chars().count() >= 12)
        {
            label = Cow::Owned(head.to_owned());
        }
    }
    (label, accent)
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
            (36, 6, 14, 17, 4)
        } else {
            (46, 8, 17, 19, 5)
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
            let (body, accent) = content(t, &words);
            let inset = pad * 2 + dot * 2 + 9;
            let max = width - inset;
            if max < 24 {
                continue;
            }
            let size = px;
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
            let w = inset + tw;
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
            let h = self.text.measure(&text, TITLE, size, true).1;
            self.text.draw(
                &mut self.canvas,
                &text,
                x + pad + 2 * dot + 9,
                cy - h / 2,
                TITLE,
                size,
                true,
                color(Rgba::new(255, 255, 255, 255), a),
                None,
            );
            self.canvas.commit_dirty_region();
        }
    }
}
