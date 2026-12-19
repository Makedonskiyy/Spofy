use super::*;

// Logical canvas is 1080 high. The same geometry is rasterised at native DPI.
fn slide(seconds: f32) -> (i32, f32) {
    let t = (seconds / 0.18).clamp(0., 1.);
    let remaining = (1. - t).powi(3);
    ((22. * remaining).round() as i32, 1. - remaining)
}

fn copy(locale: &str, incoming: bool) -> (&'static str, &'static str) {
    let (take, give, key) = match locale.split(['-', '_']).next().unwrap_or("") {
        "ru" => (
            "Взять управление?",
            "Передать управление?",
            "Для ответа нажмите",
        ),
        "de" => (
            "Steuerung übernehmen?",
            "Steuerung abgeben?",
            "Antworten mit",
        ),
        "fr" => (
            "Prendre les commandes ?",
            "Passer les commandes ?",
            "Répondre avec",
        ),
        "es" => (
            "¿Tomar el control?",
            "¿Ceder el control?",
            "Para responder pulsa",
        ),
        "it" => (
            "Prendere il controllo?",
            "Cedere il controllo?",
            "Per rispondere premi",
        ),
        "pt" => (
            "Assumir o controle?",
            "Passar o controle?",
            "Para responder, pressione",
        ),
        "tr" => ("Kontrolü al?", "Kontrolü devret?", "Yanıtla"),
        "zh" if locale.ends_with("TW") => ("接管駕駛？", "交出駕駛權？", "按鍵回覆"),
        "zh" => ("接管驾驶？", "交出驾驶权？", "按键回复"),
        _ => ("Take control?", "Offer control?", "To respond, press"),
    };
    (if incoming { take } else { give }, key)
}

impl MenyooRenderer {
    pub(in crate::render) fn draw_driver_prompt(
        &mut self,
        s: &MenyooState,
        name: &str,
        incoming: bool,
        multiple: bool,
        focused: bool,
        story: bool,
        elapsed: f32,
    ) {
        let (dy, alpha) = slide(elapsed);
        if alpha <= 0. {
            return;
        }
        let ink = |color| Self::scale_alpha(color, alpha);
        let pad = s.using_controller && s.cfg.controller_support && s.cfg.pad_open_combo_enabled;
        let ps = pad && state_use_playstation_glyphs(s);
        let (title, hint) = copy(&s.cfg.language, incoming);
        let detail = if focused {
            let clean = peer_name(name);
            if multiple {
                let name = fit_text_ellipsis(&mut self.text, clean, LABEL, 18, true, 318);
                format!("‹   {name}   ›")
            } else {
                clean.to_owned()
            }
        } else {
            let key = if pad {
                crate::config::format_pad_combo_pill_ordered(
                    s.cfg.pad_open_combo_mask,
                    s.cfg.pad_open_combo_trigger,
                    ps,
                )
            } else {
                crate::config::vk_name(s.cfg.open_key_vk)
            };
            format!("{hint}  {key}")
        };
        let detail = fit_text_ellipsis(&mut self.text, &detail, LABEL, 18, true, 374);
        let tw = self.text.measure(title, TITLE, 23, true).0;
        let dw = self.text.measure(&detail, LABEL, 18, true).0;
        let text_w = tw.max(dw).max(252);
        let (yes, no) = if pad { ("A", "B") } else { ("Enter", "Esc") };
        let chip_width =
            |this: &mut Self, key: &str| (this.text.measure(key, TITLE, 24, true).0 + 34).max(54);
        let a = chip_width(self, yes);
        let b = chip_width(self, no);
        let width = 24 + text_w + 26 + a + 10 + b + 20;
        let x = (self.canvas.logical_w() as i32 - width) / 2;
        let y = CANVAS_H as i32 - (if story { 318 } else { 156 }) + dy;
        let mid = y + 44;
        self.canvas
            .fill_rounded_rect(x, y, width, 88, 16., ink(Rgba::new(7, 7, 8, 207)));
        self.label(title, x + 24, mid - 13, TITLE, 23, true, ink(WHITE));
        self.label(
            &detail,
            x + 24,
            mid + 14,
            LABEL,
            18,
            true,
            ink(Rgba::new(255, 255, 255, 191)),
        );
        let start = x + 24 + text_w + 26;
        for (left, w, key, color, accept) in [
            (start, a, yes, GREEN, true),
            (start + a + 10, b, no, Rgba::new(255, 61, 60, 255), false),
        ] {
            let center = left + w / 2;
            self.capsule(
                left,
                mid - 23,
                w,
                46,
                ink(Rgba::new(color.r, color.g, color.b, 36)),
            );
            if ps {
                let (u, v) = (center as f32, mid as f32);
                if accept {
                    for d in [-7., 7.] {
                        self.canvas
                            .draw_line(u - 7., v - d, u + 7., v + d, 3., ink(color));
                    }
                } else {
                    self.canvas.stroke_circle(u, v, 9., 3., ink(color));
                }
            } else {
                let kw = self.text.measure(key, TITLE, 24, true).0;
                self.label(key, center - kw / 2, mid, TITLE, 24, true, ink(color));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slide_is_bounded_and_stops() {
        assert_eq!(slide(0.), (22, 0.));
        assert!(slide(0.06).0 < 22 && slide(0.06).0 > 0);
        assert_eq!(slide(0.18), (0, 1.));
        assert_eq!(slide(15.), (0, 1.));
    }

    #[test]
    fn driver_notice_layout() {
        let _guard = crate::TEST_INPUT_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let mut r = MenyooRenderer::new();
        let mut s = MenyooState::new_in_dir(std::env::temp_dir().join("menyoo-driver-preview"));
        for (i, (w, h, lw, lang, device, focus, offer)) in [
            (1920, 1080, 1920, "ru", 0, false, false),
            (1920, 1080, 1920, "ru", 0, true, false),
            (1920, 1080, 1920, "ru", 1, true, true),
            (1920, 1080, 1920, "ru", 2, true, false),
            (1280, 720, 1920, "en", 1, false, false),
            (3440, 1440, 2580, "de", 2, false, false),
            (3840, 2160, 1920, "fr", 0, true, true),
            (1920, 1080, 1920, "zh-TW", 2, true, true),
        ]
        .into_iter()
        .enumerate()
        {
            s.cfg.language = lang.into();
            s.cfg.open_key_vk = 0x24;
            s.cfg.controller_support = true;
            s.cfg.pad_open_combo_enabled = true;
            s.cfg.controller_glyphs = device;
            s.using_controller = device != 0;
            let (screen_w, screen_h) = (w, h);
            let (w, h, logical) =
                resolve_target_canvas_dims_for_aspect(screen_w, screen_h, 0, false);
            assert_eq!(logical, lw);
            r.set_surface_dims(w, h, logical);
            r.canvas.clear();
            r.canvas.reset_dirty();
            let name = if i >= 5 {
                "ОченьДлинныйНикнеймИгрокаБезПробелов123456789"
            } else {
                "Garten"
            };
            r.draw_driver_prompt(&s, name, !offer, offer, focus, false, 1.);
            let [x0, y0, x1, y1] = r.canvas.region_dirty_rect.unwrap();
            assert!(
                x0 > 0 && x1 <= w && y0 > h * 3 / 4 && y1 < h,
                "case {i}: {x0},{y0} - {x1},{y1} on {w}x{h}"
            );
            let shown_height = (y1 - y0) * screen_h as usize / h;
            assert!(shown_height >= 56 && shown_height <= (screen_h as usize) / 10);
            assert!((x0 + x1).abs_diff(w) <= 4);
            if std::env::var_os("MENYOO_EXPORT_NOTICE").is_some() {
                let mut rgba = Vec::new();
                let (left, right) = (x0 - 20, x1 + 20);
                for y in y0 - 16..y1 + 16 {
                    for &p in &r.canvas.pixels[y * w + left..y * w + right] {
                        let bg = (255 - (p >> 24)) * 31 / 255;
                        for shift in [16, 8, 0] {
                            rgba.push((((p >> shift) & 255) + bg).min(255) as u8);
                        }
                        rgba.push(255);
                    }
                }
                let path = std::path::PathBuf::from(format!("target/driver-prompt-{i}.png"));
                crate::previews::write_rgba_png(
                    &path,
                    (right - left) as u32,
                    (y1 - y0 + 32) as u32,
                    &rgba,
                )
                .unwrap();
            }
        }
    }
}
