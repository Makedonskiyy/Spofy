//! Online overlay. All layout values are in 1080p logical canvas units.
#[cfg(test)]
mod tests;
#[cfg(feature = "coop")]
mod driver_prompt;

use super::*;
use crate::{config::MenyooConfig, coop::*};

const TITLE: MenuFont = MenuFont::PlayerName;
const LABEL: MenuFont = MenuFont::HudText;
const WHITE: Rgba = Rgba::new(255, 255, 255, 255);
const SOFT: Rgba = Rgba::new(255, 255, 255, 132);
const GLASS: Rgba = Rgba::new(4, 4, 4, 153);
const GREEN: Rgba = Rgba::new(49, 195, 30, 255);
const YELLOW: Rgba = Rgba::new(240, 205, 5, 255);
const RED: Rgba = Rgba::new(255, 92, 86, 255);
const IDLE: Rgba = Rgba::new(173, 180, 190, 255);

pub(super) fn accent(rtt: Option<u32>) -> Rgba {
    match rtt {
        Some(0..=74) => GREEN,
        Some(75..=149) => YELLOW,
        Some(_) => RED,
        None => IDLE,
    }
}

// Short UI labels remain available even if no external language pack was installed.
struct Words {
    host: &'static str,
    guest: &'static str,
    public: &'static str,
    private: &'static str,
    session: &'static str,
    ms: &'static str,
    objective: &'static str,
    finish: &'static str,
}

fn words(cfg: &MenyooConfig) -> Words {
    let code = cfg.language.split(['-', '_']).next().unwrap_or("");
    let [host, guest, public, private, session, ms, objective, finish] = match code {
        "ru" => [
            "ХОСТ",
            "ГОСТЬ",
            "открытая",
            "приватная",
            "Сессия",
            "мс",
            "Цель",
            "Финиш",
        ],
        "de" => [
            "HOST",
            "GAST",
            "öffentlich",
            "privat",
            "Sitzung",
            "ms",
            "Ziel",
            "Ziel",
        ],
        "fr" => [
            "HÔTE", "INVITÉ", "publique", "privée", "Session", "ms", "Objectif", "Arrivée",
        ],
        "es" => [
            "ANFITRIÓN",
            "INVITADO",
            "pública",
            "privada",
            "Sesión",
            "ms",
            "Objetivo",
            "Meta",
        ],
        "it" => [
            "HOST",
            "OSPITE",
            "pubblica",
            "privata",
            "Sessione",
            "ms",
            "Obiettivo",
            "Traguardo",
        ],
        "pt" => [
            "ANFITRIÃO",
            "CONVIDADO",
            "pública",
            "privada",
            "Sessão",
            "ms",
            "Objetivo",
            "Chegada",
        ],
        "tr" => [
            "KURUCU",
            "MİSAFİR",
            "herkese açık",
            "özel",
            "Oturum",
            "ms",
            "Hedef",
            "Bitiş",
        ],
        "zh" if cfg.language.ends_with("TW") => [
            "房主", "訪客", "公開", "私人", "遊戲", "毫秒", "目標", "終點",
        ],
        "zh" => [
            "房主", "访客", "公开", "私人", "游戏", "毫秒", "目标", "终点",
        ],
        _ => [
            "HOST",
            "GUEST",
            "public",
            "private",
            "Session",
            "ms",
            "Objective",
            "Finish",
        ],
    };
    Words {
        host,
        guest,
        public,
        private,
        session,
        ms,
        objective,
        finish,
    }
}

pub(super) fn ping_text(rtt: Option<u32>, unit: &str) -> String {
    match rtt {
        Some(ms @ 0..=9999) => format!("{ms}{unit}"),
        Some(_) => format!("9999+{unit}"),
        None => "—".into(),
    }
}

fn count(hud: &CoopHudSnapshot) -> String {
    let players = hud.player_count.clamp(1, 64);
    format!(
        "{players}/{}",
        usize::from(hud.max_players.clamp(2, 64)).max(players)
    )
}

fn clean_label(s: &str) -> &str {
    s.split(" • ")
        .next()
        .unwrap_or(s)
        .trim()
        .trim_start_matches("[IT]")
        .trim()
        .trim_end_matches("[IT]")
        .trim()
}
fn peer_name(s: &str) -> &str {
    let s = clean_label(s);
    ["[PC] ", "[PS5] ", "[LNX] ", "[?] "]
        .iter()
        .find_map(|p| s.strip_prefix(*p))
        .unwrap_or(s)
        .trim()
}

impl MenyooRenderer {
    pub(super) fn normalize_peer_dedup_key(raw: &str) -> String {
        peer_name(raw).to_lowercase()
    }

    fn capsule(&mut self, x: i32, y: i32, w: i32, h: i32, color: Rgba) {
        self.canvas
            .fill_rounded_rect(x, y, w, h, h as f32 * 0.5, color);
    }

    // Center text by the measured line box, including script-specific font fallback.
    fn label(
        &mut self,
        text: &str,
        x: i32,
        mid: i32,
        font: MenuFont,
        size: i32,
        bold: bool,
        color: Rgba,
    ) {
        let (_, height) = self.text.measure(text, font, size, bold);
        self.text.draw(
            &mut self.canvas,
            text,
            x,
            mid - height / 2,
            font,
            size,
            bold,
            color,
            None,
        );
    }

    pub(super) fn ping_chip(&mut self, text: &str, x: i32, mid: i32, size: i32, width: i32, color: Rgba) {
        let h = size + 12;
        let y = mid - h / 2;
        let r = h as f32 * 0.5;
        self.capsule(x, y, width, h, Self::scale_alpha(color, 0.08));
        self.canvas.stroke_rounded_rect(
            x,
            y,
            width,
            h,
            r,
            r,
            r,
            r,
            1.,
            Self::scale_alpha(color, 0.05),
        );
        // Avoid caching one raster per distinct latency measurement.
        let th = self.text.measure_volatile(text, LABEL, size, true).1;
        self.text.draw_volatile(
            &mut self.canvas,
            text,
            x + 7,
            mid - th / 2,
            LABEL,
            size,
            true,
            color,
            None,
        );
    }

    pub(super) fn draw_coop_session_pill_from_hud(
        &mut self,
        hud: &CoopHudSnapshot,
        cfg: &MenyooConfig,
    ) {
        if !hud.active {
            return;
        }
        let l = words(cfg);
        let role = if hud.mode == COOP_MODE_HOST {
            l.host
        } else {
            l.guest
        };
        let visibility = if hud.is_public { l.public } else { l.private };
        let raw = hud.lobby_name.trim();
        let name = if raw.is_empty() { l.session } else { raw };
        let info = format!("{} ({visibility})", count(hud));
        let ping = ping_text(hud.rtt_ms, l.ms);
        let color = accent(hud.rtt_ms);
        let cw = self.canvas.logical_w() as i32;
        let rw = self.text.measure(role, LABEL, 19, false).0;
        let iw = self.text.measure(&info, LABEL, 15, true).0;
        let pw = self.text.measure_volatile(&ping, LABEL, 14, true).0 + 14;
        // Reserve every fixed field before fitting the user-controlled name.
        let fixed = 2 * 20 + 14 + 5 + rw + 6 + 6 + iw + 6 + pw;
        let max_width = (cw - 48).min(760);
        let name = fit_text_ellipsis(&mut self.text, name, TITLE, 19, true, max_width - fixed);
        let nw = self.text.measure(&name, TITLE, 19, true).0;
        let width = fixed + nw;
        let x = (cw - width) / 2;
        let mid = 41;
        self.capsule(x, 18, width, 46, GLASS);
        let mut tx = x + 20;
        self.canvas
            .fill_rounded_rect(tx, mid - 7, 14, 14, 2., color);
        tx += 19;
        self.label(
            role,
            tx,
            mid,
            LABEL,
            19,
            false,
            Self::scale_alpha(WHITE, 0.8),
        );
        tx += rw + 6;
        self.label(&name, tx, mid, TITLE, 19, true, WHITE);
        tx += nw + 6;
        self.label(&info, tx, mid, LABEL, 15, true, SOFT);
        self.ping_chip(&ping, tx + iw + 6, mid, 14, pw, color);
    }

    pub(super) fn draw_coop_compass_list_clamped(
        &mut self,
        markers: &[CoopCompassMarker],
        cfg: &MenyooConfig,
        pills_bottom_y: i32,
        left_clear_y: i32,
        onscreen_peers: &[String],
        avoid_rect: Option<[i32; 4]>,
    ) {
        let cw = self.canvas.logical_w() as i32;
        let l = words(cfg);
        let mut occupied = [[0i32; 3]; 12];
        let mut used = 0;
        for m in markers.iter().take(12) {
            if !m.screen_x.is_finite() || !m.screen_y.is_finite() {
                continue;
            }
            let name = match m.kind {
                CompassMarkerKind::Peer | CompassMarkerKind::PeerItCrown => {
                    let s = peer_name(&m.label);
                    if !onscreen_peers.is_empty() && onscreen_peers.contains(&s.to_lowercase()) {
                        continue;
                    }
                    if s.is_empty() { l.guest } else { s }
                }
                CompassMarkerKind::StoryObjective => l.objective,
                CompassMarkerKind::RaceFinish => l.finish,
            };
            let peer=matches!(m.kind,CompassMarkerKind::Peer|CompassMarkerKind::PeerItCrown);
            let size=if peer {16}else{18};
            let name = fit_text_ellipsis(&mut self.text,name,TITLE,size,true,(cw/5).min(212));
            let (tw, th) = self.text.measure(&name,TITLE,size,true);
            let w=tw+44;
            let h=if peer {32}else{40};
            let margin=(cw/84).clamp(16,36);
            let cx=m.screen_x.clamp(0.,cw as f32).round() as i32;
            let right=cx>cw/2;
            let mut x=if peer {if right {cw-margin-w}else{margin}} else {(cx-w/2).clamp(margin,cw-margin-w)};
            let bottom=CANVAS_H as i32-h-76;
            let top=if right {pills_bottom_y.saturating_add(12).max(86)}else{96};
            let max_y=if right {bottom}else{left_clear_y.saturating_sub(h+10).min(bottom)};
            if max_y<top {continue}
            let mut cy=m.screen_y.clamp(0.,CANVAS_H as f32);
            if peer {
                let id=super::tracking::key(&m.label,0) ^ ((right as u64)<<63);
                let animated=self.edge_history.track(id,[0.,cy],cw,true,std::time::Instant::now());
                cy=animated[1];
                let offset=animated[0].round() as i32;
                x+=if right {offset}else{-offset};
            }
            let base=(cy.round() as i32-h/2).clamp(top,max_y);
            let Some(y)=super::tracking::slot(base,[top,max_y],x,w,h,&occupied[..used]) else {continue};
            if let Some([a, b, c, d]) = avoid_rect
                && x < c + 6
                && x + w > a - 6
                && y < d + 6
                && y + h > b - 6
            {
                continue;
            }
            occupied[used] = [x, x + w, y];
            used += 1;
            self.capsule(x, y, w, h, GLASS);
            let angle = if !peer && m.arrow_angle_rad.is_finite() {
                m.arrow_angle_rad
            } else if right {
                0.
            } else {
                std::f32::consts::PI
            };
            let (s, c) = angle.sin_cos();
            let ax = if right { x + w - 16 } else { x + 16 };
            let ay = y + h / 2;
            let point = |u: f32, v: f32| (ax as f32 + u * c - v * s, ay as f32 + u * s + v * c);
            let tip = point(4.5, 0.);
            let tint = match m.kind {
                CompassMarkerKind::Peer => WHITE,
                _ => YELLOW,
            };
            for dy in [-5.8, 5.8] {
                let (u, v) = point(-1.5, dy);
                self.canvas.draw_line(u, v, tip.0, tip.1, 2.1, tint);
            }
            self.text.draw(
                &mut self.canvas,
                &name,
                x + if right { 14 } else { 29 },
                ay - th / 2,
                TITLE,
                size,
                true,
                WHITE,
                None,
            );
            self.canvas.commit_dirty_region();
        }
    }

    pub(super) fn draw_coop_session_banner(&mut self, text: &str, _cfg: &MenyooConfig) {
        if text.trim().is_empty() {
            return;
        }
        let text = fit_text_ellipsis(&mut self.text, text.trim(), LABEL, 15, true, 588);
        let w = self.text.measure_volatile(&text, LABEL, 15, true).0 + 32;
        let x = (self.canvas.logical_w() as i32 - w) / 2;
        self.capsule(x, 70, w, 32, GLASS);
        self.label(&text, x + 16, 86, LABEL, 15, true, WHITE);
    }

    pub(super) fn draw_coop_live_chat_list(
        &mut self,
        msgs: &[CoopChatMessage],
        _cfg: &MenyooConfig,
        toast_top_y: Option<i32>,
    ) -> Option<i32> {
        let mut y = toast_top_y.map_or(844, |t| t.saturating_sub(10).clamp(240, 844));
        let mut shown = false;
        for msg in msgs
            .iter()
            .rev()
            .filter(|m| m.alpha.is_finite() && m.alpha > 0.02)
            .take(6)
        {
            if y < 152 {
                break;
            }
            let sender =
                fit_text_ellipsis(&mut self.text, peer_name(&msg.sender), TITLE, 15, true, 148);
            let sw = self.text.measure(&sender, TITLE, 15, true).0;
            let gap = if sw > 0 { 9 } else { 0 };
            let body = fit_text_ellipsis(
                &mut self.text,
                msg.text.trim(),
                LABEL,
                15,
                false,
                438 - sw - gap,
            );
            let bw = self.text.measure(&body, LABEL, 15, false).0;
            y -= 32;
            self.capsule(
                34,
                y,
                sw + gap + bw + 32,
                32,
                Self::scale_alpha(GLASS, msg.alpha),
            );
            self.label(
                &sender,
                50,
                y + 16,
                TITLE,
                15,
                true,
                Self::scale_alpha(WHITE, msg.alpha),
            );
            self.label(
                &body,
                50 + sw + gap,
                y + 16,
                LABEL,
                15,
                false,
                Self::scale_alpha(WHITE, msg.alpha * 0.85),
            );
            self.canvas.commit_dirty_region();
            y -= 4;
            shown = true;
        }
        shown.then_some(y + 4)
    }

    pub(super) fn draw_coop_inline_chat_prompt(
        &mut self,
        prompt: &crate::menu::TextPrompt,
        _cfg: &MenyooConfig,
        phase: f32,
        anchor_bottom_y: i32,
    ) -> i32 {
        let y = anchor_bottom_y.saturating_sub(38).clamp(180, 1026);
        self.capsule(34, y, 470, 38, Rgba::new(4, 4, 4, 191));
        let hint = "Enter / Esc";
        let hw = self.text.measure(hint, LABEL, 12, true).0;
        self.label(hint, 488 - hw, y + 19, LABEL, 12, true, SOFT);
        // Keep the newest text and caret visible even for pasted messages.
        let raw = prompt.buffer.as_str();
        let limit = 416 - hw;
        let (mut lo, mut hi) = (0, raw.len());
        while lo < hi {
            let mut mid = lo + (hi - lo) / 2;
            while !raw.is_char_boundary(mid) {
                mid -= 1;
            }
            if self.text.measure_volatile(&raw[mid..], LABEL, 16, false).0 > limit {
                lo = mid + 1;
                while !raw.is_char_boundary(lo) {
                    lo += 1;
                }
            } else {
                hi = mid;
            }
        }
        let body = &raw[lo..];
        self.label(body, 50, y + 19, LABEL, 16, false, WHITE);
        if (phase * 2.5) as u32 % 2 == 0 {
            let w = self.text.measure_volatile(body, LABEL, 16, false).0;
            self.canvas.fill_rect(52 + w, y + 11, 1, 16, WHITE);
        }
        y
    }

    pub(super) fn roster_rect(hud: &CoopHudSnapshot) -> [i32; 4] {
        let total = hud.scoreboard.len().clamp(1, 64);
        let cols = total.div_ceil(16);
        let rows = total.div_ceil(cols);
        let col = if cols == 1 { 400 } else { 334 };
        [34, 108, 34 + col * cols as i32, 160 + rows as i32 * 34]
    }

    pub(super) fn draw_coop_quick_player_list(
        &mut self,
        hud: &CoopHudSnapshot,
        cfg: &MenyooConfig,
    ) {
        if !hud.active {
            return;
        }
        let l = words(cfg);
        let total = hud.scoreboard.len().clamp(1, 64);
        let cols = total.div_ceil(16);
        let rows = total.div_ceil(cols);
        let [x, y, right, bottom] = Self::roster_rect(hud);
        let (w, h) = (right - x, bottom - y);
        let col = w / cols as i32;
        self.canvas
            .fill_rounded_rect(x, y, w, h, 22., Rgba::new(4, 4, 4, 183));
        let info = count(hud);
        let iw = self.text.measure(&info, LABEL, 15, true).0;
        self.label(&info, x + w - 20 - iw, y + 22, LABEL, 15, true, SOFT);
        let lobby = if hud.lobby_name.trim().is_empty() {
            l.session
        } else {
            hud.lobby_name.trim()
        };
        let title = fit_text_ellipsis(&mut self.text, lobby, TITLE, 17, true, w - 56 - iw);
        self.label(&title, x + 20, y + 22, TITLE, 17, true, WHITE);
        self.canvas
            .fill_rect(x + 18, y + 42, w - 36, 1, Rgba::new(255, 255, 255, 20));
        for (i, p) in hud.scoreboard.iter().take(64).enumerate() {
            let left = x + (i / rows) as i32 * col;
            let mid = y + 61 + (i % rows) as i32 * 34;
            let state = if p.is_dead {
                RED
            } else if p.is_passive {
                IDLE
            } else {
                GREEN
            };
            self.canvas
                .fill_circle((left + 22) as f32, mid as f32, 4., state);
            let rtt = (p.rtt_ms > 0).then_some(u32::from(p.rtt_ms));
            let ping = ping_text(rtt, l.ms);
            let pw = self.text.measure_volatile(&ping, LABEL, 13, true).0 + 14;
            let right = left + col - 16 - pw;
            self.ping_chip(&ping, right, mid, 13, pw, accent(rtt));
            let mut end = right - 10;
            if p.kills != 0 || p.deaths != 0 {
                let score = format!("{}/{}", p.kills.min(9999), p.deaths.min(9999));
                end -= self.text.measure_volatile(&score, LABEL, 13, true).0;
                self.label(&score, end, mid, LABEL, 13, true, SOFT);
                end -= 8;
            }
            if p.is_host {
                end -= self.text.measure(l.host, LABEL, 11, true).0;
                self.label(l.host, end, mid, LABEL, 11, true, SOFT);
                end -= 8;
            }
            let name = if p.name.trim().is_empty() {
                l.guest
            } else {
                p.name.trim()
            };
            let name = fit_text_ellipsis(&mut self.text, name, TITLE, 15, true, end - left - 34);
            self.label(&name, left + 34, mid, TITLE, 15, true, WHITE);
            if p.is_local {
                self.canvas.fill_rect(left + 18, mid + 7, 8, 1, WHITE);
            }
        }
    }

    pub(super) fn draw_coop_party_hud_snapshot(
        &mut self,
        snap: &CoopPartyHudSnapshot,
        cfg: &MenyooConfig,
    ) -> i32 {
        let cw = self.canvas.logical_w() as i32;
        if let Some(banner) = snap.race_banner.as_deref().filter(|s| !s.is_empty()) {
            let text = fit_text_ellipsis(&mut self.text, banner, TITLE, 28, true, 520);
            let w = self.text.measure(&text, TITLE, 28, true).0 + 48;
            let x = (cw - w) / 2;
            self.capsule(x, 112, w, 56, GLASS);
            self.label(&text, x + 24, 140, TITLE, 28, true, WHITE);
            self.canvas.commit_dirty_region();
        }
        let mut y = 132;
        let l = words(cfg);
        let mut row = |text: &str| {
            let shown = fit_text_ellipsis(&mut self.text, text, LABEL, 15, true, 348);
            let w = self.text.measure_volatile(&shown, LABEL, 15, true).0 + 32;
            let x = cw - 28 - w;
            self.capsule(x, y, w, 34, GLASS);
            self.label(&shown, x + 16, y + 17, LABEL, 15, true, WHITE);
            y += 40;
        };
        // The invite code remains in the session menu. Never expose it during normal play.
        if snap.story_cutscene_active {
            row(&crate::i18n::tr("Cutscene"));
        } else if snap.story_active {
            if snap.story_has_objective {
                row(l.objective)
            } else {
                row(&crate::i18n::tr("Mission"))
            }
        }
        if snap.chaos_together_active {
            row(&crate::i18n::tr("Chaos Together"))
        }
        if snap.tag_active {
            let who = if snap.tag_local_is_it {
                crate::i18n::tr("You")
            } else if snap.tag_it_name.is_empty() {
                crate::i18n::tr("Tag")
            } else {
                std::borrow::Cow::Borrowed(snap.tag_it_name.as_str())
            };
            row(&format!(
                "{who}  {}:{:02}",
                snap.tag_rem_secs / 60,
                snap.tag_rem_secs % 60
            ));
        }
        if snap.race_phase != RACE_PHASE_IDLE {
            for s in snap.race_standings.iter().take(4) {
                row(&Self::format_coop_race_standing_line(s, &cfg.language));
            }
        }
        if y > 132 { y - 6 } else { 0 }
    }

    pub(super) fn draw_coop_feed_bottom_left(
        &mut self,
        entries: &[CoopKillfeedEntry],
        cfg: &MenyooConfig,
        anchor_bottom_y: i32,
    ) -> Option<i32> {
        let mut bottom = anchor_bottom_y.clamp(160, 1056);
        let mut visible = false;
        for e in entries
            .iter()
            .filter(|e| e.alpha.is_finite() && e.alpha > 0.02)
            .take(4)
        {
            if bottom < 188 {
                break;
            }
            let tint = match e.feed_kind {
                CoopFeedKind::PeerJoined => GREEN,
                CoopFeedKind::PeerLeft => IDLE,
                CoopFeedKind::HostMigrated => YELLOW,
                _ => RED,
            };
            let who = if e.victim_name.is_empty() {
                &e.killer_name
            } else {
                &e.victim_name
            };
            let ru = cfg.language.starts_with("ru");
            let body = match e.feed_kind {
                CoopFeedKind::PvpKill if e.message.is_empty() => {
                    let weapon = if e.weapon.is_empty() {
                        "→"
                    } else {
                        e.weapon.trim()
                    };
                    format!("{}  {weapon}  {}", e.killer_name, e.victim_name)
                }
                CoopFeedKind::PeerJoined if ru && !who.is_empty() => format!("{who} в сессии"),
                CoopFeedKind::PeerLeft if ru && !who.is_empty() => format!("{who} вне сессии"),
                CoopFeedKind::PeerKicked if ru && !who.is_empty() => {
                    format!("{who} исключён из сессии")
                }
                CoopFeedKind::HostMigrated if ru && !who.is_empty() => {
                    format!("Новый хост — {who}")
                }
                _ if !e.message.is_empty() => e.message.trim().to_owned(),
                CoopFeedKind::PeerJoined => format!("{who} joined"),
                CoopFeedKind::PeerLeft => format!("{who} left"),
                CoopFeedKind::PeerKicked => format!("{who} was kicked"),
                CoopFeedKind::HostMigrated => format!("{} — {who}", words(cfg).host),
                _ if ru => format!("{who} погиб"),
                _ => format!("{who} died"),
            };
            let text = fit_text_ellipsis(&mut self.text, &body, LABEL, 14, true, 424);
            let w = self.text.measure(&text, LABEL, 14, true).0 + 46;
            bottom -= 30;
            self.capsule(34, bottom, w, 30, Self::scale_alpha(GLASS, e.alpha));
            self.canvas.fill_circle(
                52.,
                (bottom + 15) as f32,
                3.5,
                Self::scale_alpha(tint, e.alpha),
            );
            self.label(
                &text,
                64,
                bottom + 15,
                LABEL,
                14,
                true,
                Self::scale_alpha(WHITE, e.alpha),
            );
            bottom -= 4;
            visible = true;
        }
        visible.then_some(bottom + 4)
    }
}
