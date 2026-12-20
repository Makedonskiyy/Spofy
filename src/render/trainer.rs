//! Spofy Trainer. All positions share MenuMetrics with mouse hit testing.
use super::*;
use crate::{i18n::tr, previews::PreviewKind};
use std::borrow::Cow;
use std::hash::{DefaultHasher, Hash, Hasher};

const BOLD: MenuFont = MenuFont::PlayerName;
const REG: MenuFont = MenuFont::HudText;
const WHITE: Rgba = Rgba::new(251, 251, 253, 255);
const SOFT: Rgba = Rgba::new(185, 189, 199, 255);
const BLUE: Rgba = Rgba::new(81, 176, 255, 255);
const BLACK: Rgba = Rgba::new(4, 4, 6, 221);
const LINE: Rgba = Rgba::new(255, 255, 255, 32);
const GREEN: Rgba = Rgba::new(54, 201, 43, 255);
const RED: Rgba = Rgba::new(255, 84, 81, 255);

// One entry per scanline, never a copy of the framebuffer or of the whole card.
pub(super) struct Ramp {
    height: usize,
    accent: Rgba,
    colors: Vec<u32>,
}

impl MenyooRenderer {
    pub(super) fn line_text(
        &mut self,
        text: &str,
        x: i32,
        cy: i32,
        width: i32,
        size: i32,
        font: MenuFont,
        strong: bool,
        color: Rgba,
        center: bool,
    ) {
        if width <= 0 || text.is_empty() {
            return;
        }
        let (w, h) = self.text.measure(text, font, size, strong);
        let label = if w <= width {
            Cow::Borrowed(text)
        } else {
            Cow::Owned(fit_text_ellipsis(
                &mut self.text,
                text,
                font,
                size,
                strong,
                width,
            ))
        };
        let draw_x = if center {
            x + (width - self.text.measure(&label, font, size, strong).0) / 2
        } else {
            x
        };
        self.text.draw(
            &mut self.canvas,
            &label,
            draw_x,
            cy - h / 2,
            font,
            size,
            strong,
            color,
            None,
        );
    }

    fn header_fill(&mut self, m: &MenuMetrics, accent: Rgba) {
        let (x, y, w, h) = (m.menu_x, m.header_y, m.menu_w, m.banner_h);
        let top = h / 3;
        self.canvas.fill_rounded_rect_corners(
            x,
            y,
            w,
            top,
            15.,
            15.,
            0.,
            0.,
            Rgba::new(16, 17, 20, 255),
        );
        let (x, y, w, h) = self.canvas.scale_rect(x, y + top, w, h - top);
        if w <= 0 || h <= 0 || x < 0 || y < 0 {
            return;
        }
        let (l, t, width, height) = (x as usize, y as usize, w as usize, h as usize);
        let pw = self.canvas.phys_w;
        if l + width > pw || t + height > self.canvas.phys_h {
            return;
        }
        if self
            .modern_card_cache
            .as_ref()
            .is_none_or(|r| r.height != height || r.accent != accent)
        {
            let colors = (0..height)
                .map(|i| {
                    let p = (i + 1) as f32 / height as f32;
                    let c = mix_rgba(Rgba::new(16, 17, 20, 255), accent, p * p, 255);
                    pack_premul(c.r, c.g, c.b, 255)
                })
                .collect();
            self.modern_card_cache = Some(Ramp {
                height,
                accent,
                colors,
            });
        }
        let ramp = self.modern_card_cache.as_ref().unwrap();
        self.canvas.mark_dirty_phys(x, y, x + w, y + h);
        for (i, &c) in ramp.colors.iter().enumerate() {
            let off = (t + i) * pw + l;
            self.canvas.pixels[off..off + width].fill(c);
        }
    }

    fn search_keys(&mut self, right: i32, cy: i32, row: i32, hover: f32) {
        let h = (row * 55 / 100).clamp(18, 28);
        let size = (h * 59 / 100).max(11);
        let face = mix_rgba(
            Rgba::new(48, 52, 60, 255),
            Rgba::new(46, 111, 172, 255),
            hover,
            255,
        );
        let mut x = right;
        for key in ["F", "Ctrl"] {
            let w = (self.text.measure(key, BOLD, size, true).0 + h / 2).max(h);
            x -= w;
            self.canvas.fill_rounded_rect(x, cy - h / 2, w, h, 5., face);
            self.canvas.stroke_rounded_rect(
                x,
                cy - h / 2,
                w,
                h,
                5.,
                5.,
                5.,
                5.,
                1.,
                Rgba::new(255, 255, 255, 34),
            );
            self.line_text(key, x, cy, w, size, BOLD, true, WHITE, true);
            x -= 5;
        }
    }

    pub(super) fn draw_menu_panel(&mut self, state: &MenyooState, items: &[MenuItem]) {
        let cfg = &state.cfg;
        let n = items.len();
        let visible = n.min(MENU_MAXOP);
        let m = menu_panel_metrics_for_width(cfg, visible, false, self.canvas.logical_w());
        let (x, y, w, h) = (m.menu_x, m.header_y, m.menu_w, m.banner_h);
        let accent = if cfg.rainbow_mode {
            cfg.titlebox
        } else if cfg.accent == crate::config::THEMES[0].accent {
            Rgba::new(18, 30, 46, 255)
        } else {
            mix_rgba(BLACK, cfg.accent, 0.25, 255)
        };
        let custom = self
            .custom_header
            .resolve(&cfg.custom_header_path, &state.stuff_dir);
        if let Some(img) = custom {
            self.canvas.blit_argb_top_rounded_cover(
                x,
                y,
                w,
                h,
                15.,
                img.width,
                img.height,
                &img.pixels,
            );
        } else {
            self.header_fill(&m, if cfg.gradients { accent } else { BLACK });
            let main = state.current_sub == SubmenuId::MainMenu;
            let name = if main {
                Cow::Borrowed("Spofy")
            } else {
                Cow::Owned(state.current_title())
            };
            let name = tr(&name);
            let cy = y + h / 2;
            let inset = m.row_h / 2;
            let size = if main { h * 44 / 100 } else { h * 32 / 100 };
            let text_x = x + inset + h * 53 / 100;
            let end = if main {
                x + w - inset
            } else {
                x + w - m.search_btn_right_inset - 10
            };
            // Reuse the three strokes of the Online wordmark at the menu scale.
            let mark = h as f32 * 0.32;
            for k in 0..3 {
                let xx = (x + inset + 2) as f32 + mark * k as f32 * 0.33;
                self.canvas.draw_line(
                    xx,
                    cy as f32 + mark * 0.49,
                    xx + mark * 0.32,
                    cy as f32 - mark * 0.49,
                    mark * 0.198,
                    BLUE,
                );
            }
            self.line_text(
                &name,
                text_x,
                cy,
                end - text_x,
                size,
                cfg.font_title,
                true,
                WHITE,
                !main && cfg.centre_title,
            );
            if main {
                let bh = h * 30 / 100;
                let badge = if crate::is_proxy_mode() && !crate::hook::is_installed() {
                    "OVERLAY"
                } else if cfg!(feature = "coop-standalone") {
                    "ONLINE"
                } else if cfg!(feature = "coop") {
                    "TRAINER + ONLINE"
                } else {
                    "TRAINER"
                };
                let bw = self.text.measure(badge, BOLD, bh * 55 / 100, true).0 + bh;
                let bx = text_x + self.text.measure(&name, cfg.font_title, size, true).0 + 12;
                if bx + bw <= end {
                    self.canvas.fill_rounded_rect(
                        bx,
                        cy - bh / 2,
                        bw,
                        bh,
                        5.,
                        Rgba::new(36, 65, 91, 255),
                    );
                    self.line_text(
                        badge,
                        bx,
                        cy,
                        bw,
                        bh * 55 / 100,
                        BOLD,
                        true,
                        Rgba::new(124, 200, 255, 255),
                        true,
                    );
                }
            }
        }
        if state.current_sub != SubmenuId::MainMenu {
            let (bx, by, bw, bh) = m.search_button_rect();
            let hover = state.search_btn_hover_t;
            if state.using_controller {
                self.canvas.fill_rounded_rect(
                    bx,
                    by,
                    bw,
                    bh,
                    7.,
                    mix_rgba(BLACK, BLUE, hover * 0.35, 230),
                );
                self.line_text(
                    if state_use_playstation_glyphs(state) { "□" } else { "X" },
                    bx + 4,
                    by + bh / 2,
                    bw - 8,
                    m.font_footer_px,
                    BOLD,
                    true,
                    WHITE,
                    true,
                );
            } else {
                self.search_keys(bx + bw, by + bh / 2, m.row_h, hover);
            }
        }

        let sel = resolve_effective_op(items, state.current_op);
        let (start, end) = compute_scroll_window(n, sel);
        let bottom = m.footer_y + m.footer_h;
        self.canvas.fill_rounded_rect_corners(
            x,
            y + h,
            w,
            bottom - y - h,
            0.,
            0.,
            15.,
            15.,
            Rgba::new(15, 16, 19, 244),
        );
        for (offset, item) in items[start..end].iter().enumerate() {
            self.trainer_row(
                state,
                item,
                &m,
                m.list_y + offset as i32 * m.row_h,
                start + offset == sel,
            );
        }
        let cy = m.footer_y + m.footer_h / 2;
        let count = format!("{} / {}", (sel + 1).min(n), n);
        let count_w = self.text.measure(&count, REG, m.font_footer_px, true).0;
        self.line_text(
            &count,
            x + w - 16 - count_w,
            cy,
            count_w,
            m.font_footer_px,
            REG,
            true,
            SOFT,
            false,
        );
        if n > MENU_MAXOP {
            let track = w - count_w - 54;
            let fill = (track * visible as i32 / n as i32).max(10);
            let pos = (track - fill) * start as i32 / (n - visible) as i32;
            self.canvas
                .fill_rounded_rect(x + 17, cy - 1, track, 3, 1.5, LINE);
            self.canvas
                .fill_rounded_rect(x + 17 + pos, cy - 1, fill, 3, 1.5, BLUE);
        } else if state.current_sub != SubmenuId::MainMenu || !cfg.custom_header_path.is_empty() {
            self.line_text(
                "Spofy",
                x + 16,
                cy,
                w - count_w - 46,
                m.font_footer_px,
                BOLD,
                true,
                SOFT,
                false,
            );
        }
        let Some(it) = items.get(sel) else { return };
        if let Some(color) = it.preview_colour {
            let (px, py) = compute_preview_card_rect_for_width(
                x,
                y,
                w,
                194,
                100,
                cfg.show_instructional,
                self.canvas.logical_w(),
            );
            self.canvas.fill_rounded_rect(px, py, 194, 100, 14., BLACK);
            self.canvas.fill_rounded_rect(
                px + 6,
                py + 6,
                182,
                88,
                10.,
                Rgba::new(color.r, color.g, color.b, 255),
            );
        } else if cfg.show_previews
            && let Some(spec) = &it.preview_spec
        {
            self.draw_preview_card(state, spec, x, y, w);
        }
        let repeats_caption = cfg.show_previews
            && it
                .preview_spec
                .as_ref()
                .is_some_and(|p| p.subtitle == it.description || p.title == it.description);
        if cfg.show_description_bar
            && !repeats_caption
            && !it.description.is_empty()
            && !matches!(
                it.action,
                Action::OpenTextPrompt(TextPromptKind::GlobalMenuSearch)
            )
        {
            let size = m.font_val_px;
            let desc = tr(&it.description);
            let lines = wrap_text_max_lines(&mut self.text, &desc, REG, size, w - 32, 2);
            let dh = (size + 5) * lines.len() as i32 + 18;
            let dy = if bottom + dh + 8 <= 1064 {
                bottom + 8
            } else {
                y - dh - 8
            };
            if dy >= 8 {
                self.canvas.fill_rounded_rect(x, dy, w, dh, 12., BLACK);
                for (idx, line) in lines.iter().enumerate() {
                    self.line_text(
                        line,
                        x + 16,
                        dy + 9 + (size + 5) * idx as i32 + (size + 5) / 2,
                        w - 32,
                        size,
                        REG,
                        false,
                        SOFT,
                        false,
                    );
                }
            }
        }
    }

    fn trainer_row(
        &mut self,
        state: &MenyooState,
        item: &MenuItem,
        m: &MenuMetrics,
        y: i32,
        selected: bool,
    ) {
        let (x, w, h) = (m.menu_x, m.menu_w, m.row_h);
        let cy = y + h / 2;
        let translate = tr(&item.label);
        if item.is_break {
            let raw = translate.trim().trim_matches('-').trim();
            let label = tr(raw);
            self.line_text(
                &label,
                x + 16,
                cy,
                w - 32,
                m.font_break_modern_px + 1,
                state.cfg.font_breaks,
                true,
                SOFT,
                state.cfg.centre_breaks,
            );
            return;
        }
        let armed = selected && state.pending_confirm.is_some_and(|(a, _)| item.action == a);
        let tint = if armed { RED } else { BLUE };
        let search = matches!(
            item.action,
            Action::OpenTextPrompt(TextPromptKind::GlobalMenuSearch)
        );
        let pad = (h * 28 / 100).max(9);
        let inner = x + pad;
        let width = w - 2 * pad;
        let base = if armed {
            Rgba::new(68, 27, 34, 255)
        } else if selected {
            Rgba::new(26, 45, 68, 255)
        } else if search {
            Rgba::new(10, 11, 14, 230)
        } else {
            Rgba::new(255, 255, 255, 9)
        };
        self.canvas
            .fill_rounded_rect(inner, y + 2, width, h - 4, 8., base);
        if search {
            self.canvas.stroke_rounded_rect(
                inner,
                y + 2,
                width,
                h - 4,
                8.,
                8.,
                8.,
                8.,
                1.,
                if selected {
                    Rgba::new(87, 173, 255, 150)
                } else {
                    LINE
                },
            );
        } else if selected {
            self.canvas
                .fill_rounded_rect(inner, y + 5, 3, h - 10, 1.5, tint);
        }
        let icon_x = inner + h / 2 + 2;
        let mut left = inner + pad;
        if let Some(icon) = detect_menu_icon(item, state.current_sub) {
            let sz = (self.canvas.sf(h as f32 * 0.60).round() as usize).max(ICON_SZ);
            let mask = self.icons.resolve(&state.stuff_dir, icon, sz);
            self.canvas
                .blit_alpha_mask(icon_x, cy, sz, mask, if selected { tint } else { SOFT });
            left = icon_x + h / 2;
        }
        let label_size = m.font_opt_arial_px;
        let font = if selected {
            state.cfg.font_selection
        } else {
            state.cfg.font_options
        };
        let raw_w = self.text.measure(&translate, font, label_size, true).0;
        let right = m.control_right();
        if search {
            if state.using_controller {
                if state_use_playstation_glyphs(state) {
                    self.canvas
                        .draw_ps_button((right - 12) as f32, cy as f32, PsGlyph::Cross);
                } else {
                    self.canvas
                        .fill_circle((right - 12) as f32, cy as f32, 11., GREEN);
                    self.line_text("A", right - 23, cy, 22, 14, BOLD, true, BLACK, true);
                }
            } else {
                self.search_keys(right, cy, h, if selected { 0.32 } else { 0. });
            }
            self.line_text(
                &translate,
                left,
                cy,
                right - left - m.search_btn_right_inset,
                label_size,
                font,
                true,
                if selected { WHITE } else { SOFT },
                false,
            );
            return;
        }
        let value_w = compute_right_control_max_w(w, left, right, raw_w, 10);
        let size = m.font_val_px;
        let vh = (h - 14).clamp(20, 36);
        let reserved = match &item.right {
            ItemRight::SubmenuArrow => {
                let ink = if selected {
                    tint
                } else {
                    Rgba::new(158, 167, 181, 218)
                };
                let d = h as f32 * 0.105;
                for sign in [-1., 1.] {
                    self.canvas.draw_line(
                        (right - 8) as f32,
                        cy as f32 + sign * d,
                        (right - 8) as f32 + d,
                        cy as f32,
                        (d * 0.4).max(1.45),
                        ink,
                    );
                }
                16
            }
            ItemRight::ToggleGlobe(on) | ItemRight::Tick(on) => {
                let th = (h / 2).clamp(16, 24);
                let tw = th * 19 / 10;
                let cx = if *on {
                    right - th / 2
                } else {
                    right - tw + th / 2
                };
                self.canvas.fill_rounded_rect(
                    right - tw,
                    cy - th / 2,
                    tw,
                    th,
                    th as f32 / 2.,
                    if *on {
                        Rgba::new(26, 134, 233, 255)
                    } else {
                        Rgba::new(58, 62, 70, 255)
                    },
                );
                self.canvas.fill_circle(
                    cx as f32,
                    cy as f32,
                    (th as f32 / 2. - 3.).max(5.),
                    if *on { WHITE } else { SOFT },
                );
                tw
            }
            ItemRight::None if !matches!(item.action, Action::OpenTextPrompt(_)) => 0,
            _ => {
                let (raw, adjustable) = match &item.right {
                    ItemRight::Slider { text, adjustable } => (text.as_str(), *adjustable),
                    ItemRight::Tag(val) => (val.as_str(), false),
                    _ => ("…", false),
                };
                let val = tr(raw);
                let pad = if adjustable { 42 } else { 22 };
                let vw = if adjustable {
                    m.slider_width()
                } else {
                    (self.text.measure(&val, REG, size, true).0 + pad).min(value_w)
                };
                let vx = right - vw;
                let (fill, ink) = match raw {
                    "ON" | "On" | "Enabled" => (Rgba::new(18, 54, 24, 244), GREEN),
                    "OFF" | "Off" | "Disabled" => (Rgba::new(57, 17, 19, 244), RED),
                    _ => (BLACK, if selected { BLUE } else { SOFT }),
                };
                self.canvas
                    .fill_rounded_rect(vx, cy - vh / 2, vw, vh, 6., fill);
                if adjustable {
                    self.canvas
                        .draw_chevron((vx + 11) as f32, cy as f32, 5., 2, ink);
                    self.canvas
                        .draw_chevron((right - 11) as f32, cy as f32, 5., 3, ink);
                }
                self.line_text(&val, vx + pad / 2, cy, vw - pad, size, REG, true, ink, true);
                vw
            }
        };
        let span = right - reserved - 10;
        let mut label = translate;
        if item.fav_idx.is_some() && raw_w > span - left {
            label = Cow::Owned(fit_text_preserving_bracket_suffix(
                &mut self.text,
                &label,
                font,
                label_size,
                true,
                span - left,
            ));
        }
        let tx = compute_row_text_x(left, span, raw_w.min(span - left), state.cfg.centre_options);
        self.line_text(
            &label,
            tx,
            cy,
            span - tx,
            label_size,
            font,
            true,
            if selected {
                WHITE
            } else {
                Rgba::new(220, 223, 230, 255)
            },
            false,
        );
    }

    pub(super) fn draw_preview_card(
        &mut self,
        state: &MenyooState,
        spec: &PreviewSpec,
        menu_x: i32,
        header_y: i32,
        menu_w: i32,
    ) {
        let w = (menu_w * 65 / 100).clamp(210, 390);
        let stats = crate::previews::vehicles::stats(spec);
        let image = self.previews.resolve_with_cards(&state.stuff_dir, spec);
        let (sw, sh, data) = match image {
            Some(ResolvedPreview::PortraitCard {
                width,
                height,
                pixels,
            }) => (width, height, Some(pixels)),
            Some(ResolvedPreview::Landscape(p)) => (PREVIEW_W, PREVIEW_H, Some(p)),
            None => (16, 6, None),
        };
        let hide_image = spec.kind == PreviewKind::Vehicle && data.is_none();
        // Size the actual photo first. Insetting an already 16:9 frame on
        // both axes changes the aspect ratio and leaves two wider gutters.
        const PAD: i32 = 6;
        let photo = spec.kind == PreviewKind::Vehicle && data.is_some();
        let inner_w = w - 2 * PAD;
        let inner_h = (inner_w * sh as i32 + sw as i32 / 2) / sw.max(1) as i32;
        let fit_photo = photo && (1..=600 - 2 * PAD).contains(&inner_h);
        let h = if hide_image {
            0
        } else if fit_photo {
            inner_h + 2 * PAD
        } else {
            (w * sh as i32 / sw.max(1) as i32).clamp(80, 600)
        };
        let cap = (w / 6).clamp(38, 60);
        let (x, y) = compute_preview_card_rect_for_width(
            menu_x,
            header_y,
            menu_w,
            w,
            h + cap
                + if hide_image { 0 } else { PAD }
                + if stats.is_some() { 124 + PAD } else { 0 },
            state.cfg.show_instructional,
            self.canvas.logical_w(),
        );
        if h > 0 {
            self.canvas.fill_rounded_rect(x, y, w, h, 16., BLACK);
        }
        if let Some(px) = data {
            let (iw, ih, radius) = if fit_photo {
                (inner_w, inner_h, 16. - PAD as f32)
            } else {
                let k = ((w - 8) as f32 / sw as f32).min((h - 8) as f32 / sh as f32);
                ((sw as f32 * k) as i32, (sh as f32 * k) as i32, 12.)
            };
            self.canvas.blit_argb_rounded_scaled(
                x + (w - iw) / 2,
                y + (h - ih) / 2,
                iw,
                ih,
                radius,
                sw,
                sh,
                px,
            );
        } else if !hide_image {
            let kind = match spec.kind {
                PreviewKind::Vehicle => MenuIcon::Vehicle,
                PreviewKind::Ped => MenuIcon::Player,
                PreviewKind::Weapon => MenuIcon::Weapon,
                PreviewKind::Prop => MenuIcon::Spooner,
                PreviewKind::Weather => MenuIcon::Weather,
            };
            let sz = self.canvas.sf(h as f32 * 0.49).round() as usize;
            let mask = self.icons.resolve(&state.stuff_dir, kind, sz);
            self.canvas
                .blit_alpha_mask(x + w / 2, y + h / 2, sz, mask, SOFT);
        }
        if h > 0 {
            self.canvas
                .stroke_rounded_rect(x, y, w, h, 16., 16., 16., 16., 1., LINE);
        }
        let by = if hide_image { y } else { y + h + PAD };
        self.canvas.fill_rounded_rect(x, by, w, cap, 14., BLACK);
        let title = tr(&spec.title);
        let price = stats.as_ref().and_then(|v| v.price);
        let sub = if let Some(p) = price {
            Cow::Owned(format!("${},{:03}", p / 1000, p % 1000))
        } else {
            tr(if spec.subtitle.is_empty() {
                &spec.badge
            } else {
                &spec.subtitle
            })
        };
        let size = (w / 17).clamp(14, 20);
        let right = if sub.is_empty() || sub == title {
            0
        } else {
            self.text.measure(&sub, REG, size - 1, false).0.min(w / 3)
        };
        self.line_text(
            &title,
            x + 15,
            by + cap / 2,
            w - right - 40,
            size,
            BOLD,
            true,
            WHITE,
            false,
        );
        self.line_text(
            &sub,
            x + w - 15 - right,
            by + cap / 2,
            right,
            size - 1,
            REG,
            false,
            if price.is_some() { GREEN } else { SOFT },
            false,
        );
        if let Some(stats) = stats {
            let labels = match state.cfg.language.split('-').next().unwrap_or("") {
                "ru" => ["Скорость", "Асфальт", "Бездорожье", "Места"],
                "fr" => ["Vitesse", "Route", "Hors piste", "Places"],
                "de" => ["Tempo", "Straße", "Gelände", "Sitze"],
                "pt" => ["Velocidade", "Estrada", "Terra", "Lugares"],
                "es" => ["Velocidad", "Carretera", "Tierra", "Plazas"],
                "it" => ["Velocità", "Strada", "Fuoristrada", "Posti"],
                "tr" => ["Hız", "Yol", "Arazi", "Koltuk"],
                "zh" if state.cfg.language.ends_with("TW") => ["速度", "公路", "越野", "座位"],
                "zh" => ["速度", "公路", "越野", "座位"],
                _ => ["Speed", "Road", "Off-road", "Seats"],
            };
            let sep = if matches!(
                state.cfg.language.split('-').next(),
                Some("ru" | "de" | "es" | "fr" | "pt" | "it" | "tr")
            ) {
                ','
            } else {
                '.'
            };
            let speed = format!("{}{}{} / 10", stats.speed / 10, sep, stats.speed % 10);
            let inset = w / 20;
            let col = (w - inset * 3) / 2;
            let top = by + cap + PAD;
            self.canvas.fill_rounded_rect(x, top, w, 124, 14., BLACK);
            let icons = [
                MenuIcon::Speed,
                MenuIcon::Road,
                MenuIcon::Terrain,
                MenuIcon::Seat,
            ];
            let sz = self.canvas.sf(18.).round() as usize;
            for (i, val) in [
                speed,
                stats.road.to_string(),
                stats.offroad.to_string(),
                stats.seats.to_string(),
            ]
            .iter()
            .enumerate()
            {
                let left = x + inset + (i as i32 % 2) * (col + inset);
                let cy = top + 22 + (i as i32 / 2) * 57;
                let mask = self.icons.resolve(&state.stuff_dir, icons[i], sz);
                self.canvas.blit_alpha_mask(
                    left + 9,
                    cy,
                    sz,
                    mask,
                    if i == 0 { BLUE } else { SOFT },
                );
                let mut label_px = (size - 2).max(13);
                while label_px > 11
                    && self.text.measure(labels[i], REG, label_px, false).0 > col - 23
                {
                    label_px -= 1;
                }
                self.line_text(
                    labels[i],
                    left + 23,
                    cy,
                    col - 23,
                    label_px,
                    REG,
                    false,
                    SOFT,
                    false,
                );
                self.line_text(
                    val,
                    left + 23,
                    cy + 22,
                    col - 23,
                    size,
                    BOLD,
                    true,
                    if i == 0 { BLUE } else { WHITE },
                    false,
                );
            }
        }
    }

    pub(super) fn draw_text_prompt(
        &mut self,
        prompt: &crate::menu::TextPrompt,
        cfg: &crate::config::MenyooConfig,
        _stuff_dir: &Path,
        phase: f32,
    ) {
        let scale = if cfg.menu_scale.is_finite() {
            cfg.menu_scale.clamp(0.85, 1.3)
        } else {
            1.
        };
        let u = |v: i32| (v as f32 * scale).round() as i32;
        let (w, h) = (u(540), u(172));
        let x = (self.canvas.logical_w() as i32 - w) / 2;
        let y = (1080 - h) / 2;
        self.canvas
            .fill_rounded_rect(x, y, w, h, 18., Rgba::new(13, 14, 17, 255));
        self.canvas
            .stroke_rounded_rect(x, y, w, h, 18., 18., 18., 18., 1., LINE);
        self.line_text(
            &tr(&prompt.title),
            x + u(22),
            y + u(30),
            w - u(44),
            u(22),
            BOLD,
            true,
            WHITE,
            false,
        );
        let ix = x + u(18);
        let iw = w - u(36);
        self.canvas
            .fill_rounded_rect(ix, y + u(56), iw, u(48), 10., Rgba::new(28, 30, 34, 255));
        self.canvas
            .stroke_rounded_rect(ix, y + u(56), iw, u(48), 10., 10., 10., 10., 1.4, BLUE);
        let masked = crate::menu::online_panel::secret(prompt.kind, &prompt.buffer);
        let value = if masked {
            Cow::Owned("•".repeat(prompt.buffer.chars().count()))
        } else {
            Cow::Borrowed(prompt.buffer.as_str())
        };
        let limit = iw - u(38);
        // Keep private input out of the persistent text cache. Fit a Unicode
        // suffix with logarithmically many measurements, only on overflow.
        let mut hash = DefaultHasher::new();
        (
            value.as_ref(),
            limit,
            u(20),
            self.canvas.dpi_scale.to_bits(),
        )
            .hash(&mut hash);
        let key = hash.finish();
        let start = if let Some((last, start)) = self.prompt_tail
            && key == last
            && value.is_char_boundary(start)
        {
            start
        } else if self.text.measure_volatile(&value, REG, u(20), true).0 <= limit {
            0
        } else {
            let dots = self.text.measure_volatile("…", REG, u(20), true).0;
            let (mut lo, mut hi) = (0, value.len());
            while lo < hi {
                let mut mid = (lo + hi) / 2;
                while !value.is_char_boundary(mid) {
                    mid -= 1;
                }
                if self
                    .text
                    .measure_volatile(&value[mid..], REG, u(20), true)
                    .0
                    + dots
                    > limit
                {
                    lo = mid + value[mid..].chars().next().unwrap().len_utf8();
                } else {
                    hi = mid;
                }
            }
            lo
        };
        // A caret blink reuses the offset without storing the user's string.
        self.prompt_tail = Some((key, start));
        let shown = if start == 0 {
            Cow::Borrowed(value.as_ref())
        } else {
            Cow::Owned(format!("…{}", &value[start..]))
        };
        let shown = shown.as_ref();
        let (tw, th) = self.text.measure_volatile(shown, REG, u(20), true);
        let tx = ix + u(14);
        self.text.draw_volatile(
            &mut self.canvas,
            shown,
            tx,
            y + u(80) - th / 2,
            REG,
            u(20),
            true,
            WHITE,
            None,
        );
        if ((phase * 2.) as u32) % 2 == 0 {
            self.canvas
                .fill_rect(tx + tw + 2, y + u(69), 2, u(22), BLUE);
        }
        for (i, line) in
            wrap_text_max_lines(&mut self.text, &tr(&prompt.hint), REG, u(16), w - u(44), 2)
                .iter()
                .enumerate()
        {
            self.line_text(
                line,
                x + u(22),
                y + u(126 + 21 * i as i32),
                w - u(44),
                u(16),
                REG,
                false,
                SOFT,
                false,
            );
        }
    }
}
