use super::*;
use std::time::Duration;

fn sample(dir: &Path) -> MenyooState {
    let mut state = MenyooState::new_in_dir(dir.to_owned());
    state.is_open = true;
    state.toasts.clear();
    state.cfg.show_notifications = true;
    state.cfg.language = "ru-RU".into();
    state
}

fn burst(s: &mut MenyooState) {
    for (sender, msg) in [
        ("Joined Room", "Connected to room A1B2C3!"),
        ("Join Room Failed", "Unexpected server response."),
        ("Spofy", "Настройки сохранены"),
        ("Vehicle", "Транспорт отремонтирован"),
        (
            "Spofy",
            "Слишком длинное уведомление с пояснением для проверки того, что ни при каких обстоятельствах текст не выйдет за отведённые границы экрана.",
        ),
        ("Event", "6"),
        ("Event", "7"),
    ] {
        s.push_toast(sender, "", msg, Duration::from_secs(5), false);
    }
}

#[test]
fn notice_slots_keep_order_and_do_not_tick_at_rest() {
    let _guard = crate::TEST_INPUT_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().unwrap();
    let mut s = sample(tmp.path());
    burst(&mut s);
    let at = s.toasts[0].created_at;
    assert_eq!(s.toasts.len(), 7);
    s.push_toast("Event", "", "7", Duration::from_secs(5), false);
    assert_eq!(s.toasts.len(), 7);
    s.dirty = false;
    s.advance_notices(at + Duration::from_millis(650));
    assert!(!s.dirty);
    s.advance_notices(at + Duration::from_millis(1050));
    assert!(s.dirty && s.toasts[0].alpha(at + Duration::from_millis(1050)) < 1.);
    let first = at + Duration::from_millis(1200);
    s.advance_notices(first);
    assert_eq!(s.toasts[4].body, "6");
    assert_eq!(s.toasts[4].created_at, first);
    s.advance_notices(first + Duration::from_millis(250));
    assert_eq!(s.toasts[4].body, "7");
    s.advance_notices(first + Duration::from_secs(6));
    assert!(s.toasts.is_empty());
    for i in 0..100 {
        s.push_toast("Test", "", &format!("{i}"), Duration::from_secs(5), false);
    }
    assert_eq!(s.toasts.len(), 16);
    assert_eq!(s.toasts[0].body, "0");
}

fn save(r: &MenyooRenderer, name: &str) {
    let mut data = Vec::with_capacity(r.canvas.pixels.len() * 4);
    for &p in &r.canvas.pixels {
        let a = 255 - (p >> 24);
        for (c, b) in [((p >> 16) & 255, 76), ((p >> 8) & 255, 82), (p & 255, 94)] {
            data.push((c + a * b / 255).min(255) as u8);
        }
        data.push(255);
    }
    crate::previews::write_rgba_png(
        &Path::new("dist/spofy").join(format!("{name}.png")),
        r.canvas.phys_w as u32,
        r.canvas.phys_h as u32,
        &data,
    )
    .unwrap();
}

#[test]
#[ignore = "Export real renderer frames without launching a game"]
fn export_spofy_trainer() {
    let _guard = crate::TEST_INPUT_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let _lang = crate::i18n::test_lock();
    let tmp = tempfile::tempdir().unwrap();
    let mut s = sample(tmp.path());
    let mut r = MenyooRenderer::new();
    r.suppress_external_hud_overlays = true;
    crate::i18n::init_languages(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("config"),
        "ru-RU",
    );
    for (name, page, lang, w, h, lw, scale) in [
        ("main", SubmenuId::MainMenu, "ru-RU", 1920, 1080, 1920, 1.),
        (
            "vehicle",
            SubmenuId::VehicleOptions,
            "en",
            1920,
            1080,
            1920,
            1.,
        ),
        (
            "settings",
            SubmenuId::SettingsAppearance,
            "ru-RU",
            1280,
            720,
            1920,
            1.,
        ),
        (
            "compact",
            SubmenuId::PlayerOptions,
            "fr-FR",
            1920,
            1080,
            1920,
            0.75,
        ),
        (
            "wide",
            SubmenuId::VehicleCustoms,
            "zh-CN",
            3440,
            1440,
            2580,
            1.4,
        ),
        (
            "input",
            SubmenuId::VehicleSpawner,
            "ru-RU",
            1920,
            1080,
            1920,
            1.,
        ),
        (
            "preview",
            SubmenuId::VehicleSpawner,
            "ru-RU",
            1920,
            1080,
            1920,
            1.,
        ),
        (
            "notices",
            SubmenuId::MainMenu,
            "ru-RU",
            1920,
            1080,
            1920,
            1.,
        ),
        (
            "online",
            SubmenuId::CoopOnline,
            "ru-RU",
            1920,
            1080,
            1920,
            1.,
        ),
        (
            "four-k",
            SubmenuId::SettingsAppearance,
            "de-DE",
            3840,
            2160,
            1920,
            1.4,
        ),
    ] {
        assert!(crate::i18n::set_language(lang));
        s.cfg.language = lang.into();
        s.cfg.modern_ui = name != "compact";
        s.cfg.menu_scale = scale;
        s.cfg.menu_pos_x = if name == "wide" { 1.0 } else { 0. };
        s.using_controller = matches!(name, "settings" | "wide");
        s.current_sub = page;
        s.current_op = if name == "settings" { 6 } else { 0 };
        s.is_open = name != "notices";
        s.text_prompt = None;
        s.toasts.clear();
        if matches!(name, "notices" | "online" | "main") {
            burst(&mut s);
            if name == "main" {
                s.toasts.truncate(2);
            }
            for t in &mut s.toasts {
                t.created_at -= Duration::from_millis(350);
            }
        }
        if name == "input" {
            s.open_text_prompt(TextPromptKind::VehicleSearch);
            s.text_prompt.as_mut().unwrap().buffer =
                "Автомобиль с очень длинным названием для поиска 1234567890".into();
        }
        s.veh_spawner_folder = None;
        if name == "preview" {
            s.live_vehicles = vec![crate::trainer::CheatVehicleEntry {
                preset: 0,
                name: "Truffade Thrax".into(),
                model_name: "thrax".into(),
                category: "Super".into(),
                has_display_name: true,
                hash64: 0x98616824b640027a,
            }];
            s.veh_spawner_folder = Some(0);
            s.cfg.show_previews = true;
            s.current_op = s
                .build_items()
                .iter()
                .position(|it| it.preview_spec.is_some())
                .expect("vehicle row");
        }
        r.set_surface_dims(w, h, lw);
        r.render(&s);
        if name == "notices" {
            // Previous frame had a preview. Closing the menu must clear it.
            assert_eq!(r.canvas.pixels[100 * w + 640], 0);
        }
        if name == "input" {
            let tail = r.prompt_tail.unwrap();
            assert!(tail.1 > 0);
            r.render(&s);
            assert_eq!(r.prompt_tail, Some(tail));
        }
        save(&r, name);
    }
    s.is_open = false;
    s.cfg.language = "ru-RU".into();
    s.cfg.show_instructional = true;
    let mut editor = MenyooRenderer::new();
    editor.set_surface_dims(1920, 1080, 1920);
    editor.editor_camera(&s, &dragging_car());
    save(&editor, "editor");
    crate::i18n::set_language("en");
}

fn dragging_car() -> crate::hook::SpoonerAimState {
    crate::hook::SpoonerAimState {
        spooner_cam_active: true,
        objects_count: 4,
        peds_count: 1,
        vehicles_count: 2,
        total_count: 7,
        hovered_ptr: 1,
        hovered_kind: 1,
        hovered_name: "Truffade Thrax".into(),
        dragging: true,
        drag_dist: 7.5,
        ..Default::default()
    }
}

#[test]
fn editor_and_flight_hints_fit_narrow_and_wide_screens() {
    let _guard = crate::TEST_INPUT_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().unwrap();
    let mut s = sample(tmp.path());
    s.is_open = false;
    s.cfg.show_instructional = true;
    let previous_width = active_logical_canvas_w();
    for (w, h, lw, lang) in [(960, 720, 1440, "ru-RU"), (2560, 1080, 2560, "en")] {
        s.cfg.language = lang.into();
        for flight in [true, false] {
            let mut r = MenyooRenderer::new();
            r.set_surface_dims(w, h, lw);
            if flight {
                r.flight_hud(&s);
            } else {
                let mut aim = dragging_car();
                aim.hovered_name = "Очень длинное имя ".repeat(20);
                r.editor_camera(&s, &aim);
            }
            // Small displays use a downscaled 1080p backing surface.
            let (w, h) = (r.canvas.phys_w, r.canvas.phys_h);
            assert!(r.canvas.pixels[w * (h - h / 10)..].iter().any(|&p| p != 0));
            assert!(
                r.canvas
                    .pixels
                    .chunks_exact(w)
                    .all(|row| row[0] == 0 && row[w - 1] == 0)
            );
        }
    }
    ACTIVE_LOGICAL_CANVAS_W.store(previous_width, Ordering::Relaxed);
}

#[test]
fn panel_keeps_clear_of_guide_and_long_descriptions() {
    let mut cfg = crate::config::MenyooConfig::default();
    cfg.show_instructional = true;
    cfg.show_description_bar = true;
    for roomy in [true, false] {
        cfg.modern_ui = roomy;
        for scale in [0.75, 1., 1.2, 1.35, 1.4] {
            cfg.menu_scale = scale;
            for x in [-1., 0., 0.4, 1.] {
                cfg.menu_pos_x = x;
                cfg.menu_pos_y = x;
                for width in [1920, 2580, 3840] {
                    let m = menu_panel_metrics_for_width(&cfg, MENU_MAXOP, false, width);
                    let bottom = m.footer_y + m.footer_h + 26 + 2 * (m.font_val_px + 5);
                    assert!(bottom <= 1008 && m.header_y >= 8);
                    assert!(m.menu_x >= 16 && m.menu_x + m.menu_w <= width as i32 - 16);
                    assert!(m.slider_width() > 2 * m.font_val_px + 42);
                }
            }
        }
    }
}

#[test]
fn photo_insets_are_equal_on_all_four_sides_at_native_and_scaled_dpi() {
    let _guard = crate::TEST_INPUT_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().unwrap();
    let s = sample(tmp.path());
    let dir = s.stuff_dir.join("Previews/vehicles");
    std::fs::create_dir_all(&dir).unwrap();
    let mut image = Vec::new();
    image_webp::WebPEncoder::new(&mut image)
        .encode(&[255; 16 * 9 * 3], 16, 9, image_webp::ColorType::Rgb8)
        .unwrap();
    std::fs::write(dir.join("1234567890abcdef.webp"), image).unwrap();
    let spec = crate::previews::PreviewSpec {
        kind: crate::previews::PreviewKind::Vehicle,
        hash_hex: "1234567890abcdef".into(),
        title: "Test".into(),
        subtitle: String::new(),
        badge: String::new(),
        exact_slug: String::new(),
        category_slug: String::new(),
    };
    let mut r = MenyooRenderer::new();
    for (width, height, pad) in [(1920, 1080, 6), (2560, 1440, 8), (3840, 2160, 12)] {
        r.set_surface_dims(width, height, 1920);
        for menu in [320, 452, 600] {
            r.canvas.clear();
            r.draw_preview_card(&s, &spec, 115, 63, menu);
            let w = (menu * 65 / 100).clamp(210, 390);
            let h = ((w - 12) * 9 + 8) / 16 + 12;
            let (x, y, w, h) = r.canvas.scale_rect(115 + menu + 20, 63, w, h);
            for (dx, dy, sx, sy) in [
                (0, h / 2, 1, 0),
                (w - 1, h / 2, -1, 0),
                (w / 2, 0, 0, 1),
                (w / 2, h - 1, 0, -1),
            ] {
                let inset = (0..20).find(|n| {
                    let i = (y + dy + sy * n) as usize * width + (x + dx + sx * n) as usize;
                    r.canvas.pixels[i] == 0xffffffff
                });
                assert_eq!(inset, Some(pad), "{width} / {menu}, edge {dx},{dy}");
            }
        }
    }
}
