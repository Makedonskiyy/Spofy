use super::*;
use crate::menu::online_panel::{PAGES, QUICK};
use std::path::Path;

fn state(dir: &Path) -> MenyooState {
    let mut s = MenyooState::new_in_dir(dir.to_owned());
    s.is_open = true;
    s.cfg.mouse_support = true;
    s.cfg.aspect_safe_ui = true;
    s.current_sub = PAGES[0];
    s.cfg.coop_player_name = "Garten".into();
    s.cfg.coop_lobby_name = "Night Drive".into();
    s.cfg.coop_lobby_public = false;
    s.stack.push((SubmenuId::MainMenu, 0));
    s.toasts.clear();
    s
}
fn press(s: &mut MenyooState, r: Rect) {
    s.handle_mouse(r.0 + r.2 / 2, r.cy(), true, false, 0);
}
#[test]
fn all_online_actions_fit_shared_hit_map_and_scroll() {
    let _guard = crate::TEST_INPUT_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().unwrap();
    let mut s = state(tmp.path());
    assert_eq!(
        s.online_quick_items()
            .iter()
            .map(|it| it.action)
            .collect::<Vec<_>>(),
        QUICK
    );
    for width in [1920, 2580, 3840] {
        let g = Layout::new(width);
        assert!(g.info > g.list + g.width && g.info + g.detail_width < width);
        for (page, sub) in PAGES.iter().enumerate() {
            s.current_sub = *sub;
            assert!(s.online_open() && !s.overlay_aspect_safe());
            assert!(g.tab(page).0 + g.tab(page).2 < g.rail);
            let items = s.panel_items();
            let original = s.build_items();
            assert!(!items.is_empty());
            assert!(
                items
                    .iter()
                    .map(|v| v.action)
                    .eq(original.iter().map(|v| v.action))
            );
            let mut first = 0;
            for (i, it) in items.iter().enumerate().filter(|(_, it)| !it.is_break) {
                let rows = g.rows(&items, i, first);
                let r = rows.iter().find(|row| row.0 == i).unwrap().1;
                assert!(r.1 >= 196 && r.1 + r.3 < 975);
                assert!(
                    rows.windows(2)
                        .all(|pair| pair[0].1.1 + pair[0].1.3 <= pair[1].1.1)
                );
                first = rows[0].0;
                if matches!(
                    it.right,
                    ItemRight::Slider {
                        adjustable: true,
                        ..
                    }
                ) {
                    assert_eq!(g.adjust(r.0 + r.2 - 221), -1);
                    assert_eq!(g.adjust(r.0 + r.2 - 35), 1);
                }
            }
        }
    }
}

#[test]
fn online_pointer_dialog_and_back_are_scoped() {
    let _guard = crate::TEST_INPUT_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().unwrap();
    let mut s = state(tmp.path());
    let g = Layout::new(active_logical_canvas_w() as i32);
    let list = s.panel_items();
    let join = list
        .iter()
        .position(|v| v.action == Action::CoopJoinSmartOrPrompt)
        .unwrap();
    let r = g
        .rows(&list, join, 0)
        .into_iter()
        .find(|r| r.0 == join)
        .unwrap()
        .1;
    s.handle_mouse(r.0 + 20, r.cy(), false, false, 0);
    assert_eq!(s.current_op, join);
    press(&mut s, r);
    assert_eq!(
        s.text_prompt.as_ref().unwrap().kind,
        TextPromptKind::CoopRoomCode
    );
    for ch in "Z49-2XP:secret".chars() {
        s.handle_text_input(Some(ch), false, false, false);
    }
    assert_eq!(
        masked_input(
            TextPromptKind::CoopRoomCode,
            &s.text_prompt.as_ref().unwrap().buffer,
            false
        ),
        "Z49-2XP:••••••"
    );
    press(&mut s, g.tab(2));
    assert_eq!(s.current_sub, PAGES[0]);
    press(&mut s, g.eye);
    assert!(s.panel.reveal);
    press(&mut s, g.cancel);
    assert!(s.text_prompt.is_none());
    press(&mut s, g.quick(3));
    assert!(!s.panel.reveal);
    assert_eq!(
        s.text_prompt.as_ref().unwrap().kind,
        TextPromptKind::CoopRoomPassword
    );
    press(&mut s, g.dismiss);
    press(&mut s, g.profile);
    assert_eq!(
        s.text_prompt.as_ref().unwrap().kind,
        TextPromptKind::CoopPlayerName
    );
    press(&mut s, g.cancel);
    press(&mut s, g.tab(5));
    assert_eq!(s.current_sub, PAGES[5]);
    press(&mut s, g.tab(3));
    assert_eq!(s.current_sub, PAGES[3]);
    press(&mut s, g.back);
    assert_eq!(s.current_sub, PAGES[0]);
    s.nav_back(false);
    assert!(s.is_open && s.overlay_aspect_safe());
    assert_eq!(s.current_sub, SubmenuId::MainMenu);
    s.current_sub = PAGES[0];
    press(&mut s, g.close);
    assert!(!s.is_open);
}

#[test]
fn online_confirm_rechecks_action_after_live_change() {
    let _guard = crate::TEST_INPUT_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().unwrap();
    let mut s = state(tmp.path());
    s.current_sub = PAGES[5];
    s.current_op = 1;
    let before = s.cfg.coop_show_session_bar;
    s.pending_confirm = Some((Action::CoopKickPeer(31), Instant::now()));
    s.nav_select(false);
    assert!(s.pending_confirm.is_none());
    assert_eq!(before, s.cfg.coop_show_session_bar);
    for a in [
        Action::CoopKickPeer(9),
        Action::CoopBanPeer(8),
        Action::CoopLeaveLobby,
        Action::CoopClearRecentRelays,
    ] {
        assert!(destructive(a));
        s.pending_confirm = Some((a, Instant::now()));
        s.nav_back(false);
        assert_eq!(s.current_sub, PAGES[5]);
        assert!(s.pending_confirm.is_none());
    }
}

#[test]
fn selection_patch_matches_complete_redraw_at_native_and_scaled_dpi() {
    let _guard = crate::TEST_INPUT_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().unwrap();
    let mut s = state(tmp.path());
    let _ = crate::coop::leave_lobby();
    let mut r = MenyooRenderer::new();
    for (w, h, lw) in [(1920, 1080, 1920), (3440, 1440, 2580), (3840, 2160, 1920)] {
        r.set_surface_dims(w, h, lw);
        for sub in [PAGES[0], PAGES[4], PAGES[6]] {
            s.current_sub = sub;
            s.cfg.language = if sub == PAGES[4] { "ru-RU" } else { "en-US" }.into();
            let items = s.panel_items();
            let rows = Layout::new(lw as i32).rows(&items, 0, 0);
            let mut rows = rows.into_iter().filter(|(i, _)| !items[*i].is_break);
            let (i, a) = rows.next().unwrap();
            let (j, b) = rows.next().unwrap();
            s.current_op = i;
            s.panel.pointer = Some((a.0 + 13, a.cy()));
            r.render(&s);
            s.current_op = j;
            s.panel.pointer = Some((b.0 + 13, b.cy()));
            r.render(&s);
            let area: usize = r
                .last_upload_rects()
                .iter()
                .map(|[l, t, r, b]| (r - l) * (b - t))
                .sum();
            println!("{w}x{h} {sub:?} selection upload {area} / {}", w * h);
            assert!(area > 0 && area < w * h / 2);
            let patched = r.canvas.pixels.clone();
            r.panel_cache = Default::default();
            r.render(&s);
            if let Some(at) = patched
                .iter()
                .zip(&r.canvas.pixels)
                .position(|(a, b)| a != b)
            {
                panic!(
                    "{sub:?} stale pixel at ({}, {}) for {w}x{h}",
                    at % w,
                    at / w
                );
            }
        }
    }
    r.set_surface_dims(1920, 1080, 1920);
}

#[test]
fn pointer_motion_is_not_limited_by_page_cadence() {
    let _guard = crate::TEST_INPUT_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().unwrap();
    let mut s = state(tmp.path());
    let mut r = MenyooRenderer::new();
    s.panel.pointer = Some((500, 35));
    // Compare cursor patches against the same lobby frame, even when a
    // background discovery update changes the live list between the draws.
    let items = s.panel_items();
    let hud = crate::coop::hud_snapshot();
    r.draw_online_view(&s, &items, 0., &hud);
    s.dirty = false;
    s.panel.interactive = false;
    // At 40 base FPS a page timer of 30 ms used to skip every second pointer update.
    for i in 1..=40 {
        s.handle_mouse(500 + i * 2, 35, false, false, 0);
        assert!(!crate::online_redraw(
            false,
            s.panel.interactive,
            25,
            s.dirty
        ));
        assert!(r.update_online_pointer(&s));
        let area: usize = r
            .last_upload_rects()
            .iter()
            .map(|[l, t, r, b]| (r - l) * (b - t))
            .sum();
        assert!(area > 0 && area < 2000);
    }
    s.panel.native_cursor = true;
    assert!(r.update_online_pointer(&s)); // erase last software pointer
    let clean = r.canvas.pixels.clone();
    s.handle_mouse(750, 35, false, false, 0);
    assert!(!r.update_online_pointer(&s));
    r.panel_cache = Default::default();
    r.draw_online_view(&s, &items, 0., &hud);
    assert!(r.canvas.pixels == clean);
    let g = Layout::new(1920);
    s.handle_mouse(g.tab(2).0 + 8, g.tab(2).cy(), false, false, 0);
    assert!(s.dirty && s.panel.interactive);
    assert!(crate::online_redraw(false, s.panel.interactive, 1, s.dirty));
    s.dirty = false;
    s.panel.interactive = false;
    s.handle_mouse(g.tab(2).0 + 15, g.tab(2).cy(), false, false, 0);
    assert!(!s.dirty && !s.panel.interactive);
    assert!(crate::online_redraw(false, false, 125, false));
}

#[test]
fn cursor_patches_match_fresh_frames_and_idle_skips_upload() {
    let _guard = crate::TEST_INPUT_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().unwrap();
    let mut s = state(tmp.path());
    // Compare the same input frame on every pass. Live connection status and
    // device detection can change between the cached and full rasterizations.
    s.cfg.controller_glyphs = 1;
    let items = s.panel_items();
    let hud = crate::coop::CoopHudSnapshot::default();
    let mut r = MenyooRenderer::new();
    s.current_op = 1;
    for (w, h, lw) in [(1920, 1080, 1920), (3440, 1440, 2580), (3840, 2160, 1920)] {
        r.set_surface_dims(w, h, lw);
        s.panel.pointer = Some((600, 275));
        r.draw_online_view(&s, &items, 0., &hud);
        if w == 1920 {
            let Rect(x, y, _, height) = Layout::new(1920).tab(0);
            let accent = pack_premul(10, 103, 235, 255);
            assert_eq!(height, 80);
            for j in y..y + height {
                let left = (j as usize) * w + x as usize;
                if (y + 14..y + 70).contains(&j) {
                    assert_eq!(&r.canvas.pixels[left..left + 8], &[accent; 8]);
                } else if !(y + 10..y + 74).contains(&j) {
                    assert_ne!(r.canvas.pixels[left + 4], accent);
                }
                assert_ne!(r.canvas.pixels[left - 1], accent);
                assert_ne!(r.canvas.pixels[left + 8], accent);
            }
        }
        let bytes = r.panel_cache.scratch_bytes();
        println!("{w}x{h}: {bytes} cursor bytes");
        assert!(bytes > 0 && bytes <= 12 * 1024);
        r.draw_online_view(&s, &items, 0., &hud);
        assert!(r.last_upload_rects().is_empty());
        for pos in [(710, 278), (714, 281), (lw as i32 - 1, 1079), (0, 0)] {
            s.panel.pointer = Some(pos);
            r.draw_online_view(&s, &items, 0., &hud);
            let area: usize = r
                .last_upload_rects()
                .iter()
                .map(|[l, t, r, b]| (r - l) * (b - t))
                .sum();
            assert!(area > 0 && area <= 7000, "{area}");
        }
        let pixels = r.canvas.pixels.clone();
        r.panel_cache = Default::default();
        r.draw_online_view(&s, &items, 0., &hud);
        assert!(pixels == r.canvas.pixels, "stale cursor at {w}x{h}");
        s.cfg.coop_lobby_public = !s.cfg.coop_lobby_public;
        r.draw_online_view(&s, &items, 0., &hud);
        assert_eq!(r.last_upload_rects(), &[[0, 0, w, h]]);
    }
    s.is_open = false;
    r.render(&s);
    assert_eq!(r.panel_cache.scratch_bytes(), 0);
    assert!(r.last_upload_rects().contains(&[0, 0, 3840, 2160]));
    r.set_surface_dims(1920, 1080, 1920);
}

fn friend() -> crate::coop::CoopScoreboardRow {
    crate::coop::CoopScoreboardRow {
        peer_id: 42,
        name: "Александр".into(),
        in_vehicle: true,
        kills: 5,
        deaths: 2,
        rtt_ms: 46,
        ..Default::default()
    }
}

#[test]
fn moderation_requires_a_host_and_a_remote_player() {
    let mut p = friend();
    let actions = |p: &crate::coop::CoopScoreboardRow, host| {
        MenyooState::online_player_actions(p, host, true)
            .into_iter()
            .map(|it| it.action)
            .collect::<Vec<_>>()
    };
    let full = actions(&p, true);
    for a in [
        Action::CoopBanPeer(42),
        Action::CoopKickPeer(42),
        Action::CoopBoardFriendsCar(42),
        Action::CoopTeleportToSpecificPeer(42),
    ] {
        assert!(full.contains(&a))
    }
    assert!(!actions(&p, false).into_iter().any(destructive));
    p.is_local = true;
    assert!(!actions(&p, true).into_iter().any(destructive));
}

#[test]
fn prompts_follow_the_device_and_visibility_setting() {
    let _guard = crate::TEST_INPUT_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().unwrap();
    let mut s = state(tmp.path());
    s.current_op = 1;
    s.cfg.show_instructional = true;
    let mut r = MenyooRenderer::new();
    let footer = |r: &MenyooRenderer| {
        r.canvas
            .pixels
            .chunks_exact(1920)
            .skip(997)
            .take(42)
            .flat_map(|row| row[408..710].iter().copied())
            .collect::<Vec<_>>()
    };
    r.render(&s);
    let enter = footer(&r);
    s.using_controller = true;
    s.cfg.controller_glyphs = 1;
    r.render(&s);
    let xbox = footer(&r);
    s.cfg.controller_glyphs = 2;
    r.render(&s);
    let ps = footer(&r);
    assert!(xbox != enter && ps != enter && ps != xbox);
    s.cfg.show_instructional = false;
    r.render(&s);
    assert!(
        footer(&r)
            .iter()
            .all(|&p| p == pack_premul(BG.r, BG.g, BG.b, 255))
    );
}

#[test]
fn full_health_has_no_bar() {
    let _guard = crate::TEST_INPUT_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let mut r = MenyooRenderer::new();
    let cfg = crate::config::MenyooConfig::default();
    let mut sample = |health_pct| {
        r.canvas.clear();
        r.canvas.reset_dirty();
        let tag = crate::coop::CoopNametag {
            label: "Garten".into(),
            screen_x: 960.,
            screen_y: 540.,
            distance_m: 15.,
            health_pct,
            ..Default::default()
        };
        r.draw_coop_nametag_list(&[tag], &cfg);
        let [left, top, _, _] = r.canvas.dirty_rect.unwrap();
        r.canvas.pixels[(top + 33) * 1920 + left + 25]
    };
    assert_eq!(sample(100), pack_premul(4, 4, 4, 153));
    assert_eq!(sample(99), pack_premul(49, 195, 30, 255));
    assert_eq!(sample(20), pack_premul(255, 99, 91, 255));
}

fn save(r: &MenyooRenderer, n: usize) {
    let mut bytes = Vec::with_capacity(r.canvas.pixels.len() * 4);
    for &p in &r.canvas.pixels {
        bytes.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8, 255]);
    }
    let file = std::path::PathBuf::from(format!("dist/online-menu/{n:02}.png"));
    crate::previews::write_rgba_png(
        &file,
        r.canvas.phys_w as u32,
        r.canvas.phys_h as u32,
        &bytes,
    )
    .unwrap();
}

#[test]
#[ignore = "exports the actual menu frames without starting the game"]
fn export_online_menu() {
    let _guard = crate::TEST_INPUT_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let _languages = crate::i18n::test_lock();
    let tmp = tempfile::tempdir().unwrap();
    let mut s = state(tmp.path());
    let mut r = MenyooRenderer::new();
    let _ = s.panel_items();
    crate::i18n::init_languages(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("config"),
        "ru-RU",
    );
    let langs = [
        "ru-RU", "en", "zh-CN", "de-DE", "fr-FR", "pt-BR", "tr-TR", "it-IT", "es-ES", "zh-TW",
    ];
    // Append English copies of Play, Join by code and Players for the README.
    for (frame, n) in (0..31).chain([0, 7, 22]).enumerate() {
        let lang = if frame >= 31 {
            if frame == 31 {
                s = state(tmp.path());
            }
            "en"
        } else if (13..22).contains(&n) {
            langs[n - 12]
        } else {
            langs[0]
        };
        assert!(crate::i18n::set_language(lang));
        s.cfg.language = lang.into();
        let (w, h, lw) = match n {
            11 => (3440, 1440, 2580),
            12 => (3840, 2160, 1920),
            13 => (5120, 1440, 3840),
            _ => (1920, 1080, 1920),
        };
        r.set_surface_dims(w, h, lw);
        s.current_sub = PAGES[match n {
            0..=6 => n,
            9 => 6,
            22 | 23 => 2,
            12 => 5,
            _ => 0,
        }];
        s.current_op = match n {
            9 => usize::MAX,
            11 => 4,
            _ => 1,
        };
        s.using_controller = matches!(n, 24..=26 | 28 | 29);
        s.cfg.controller_glyphs = if matches!(n, 24 | 29) { 1 } else { 2 };
        if n == 26 {
            s.current_op = 2
        }
        s.panel = Default::default();
        if n == 30 {
            s.cfg.coop_player_name = "ОченьДлинныйНикИгрока123".into();
            s.cfg.coop_lobby_name = "Длинное название группы".into();
        }
        if n == 27 {
            s.panel.pointer = Some((132, Layout::new(1920).tab(2).cy()));
            s.panel.hover_controls = true;
        }
        s.toasts.clear();
        if matches!(n, 7 | 8 | 29) {
            s.open_text_prompt(if n != 8 {
                TextPromptKind::CoopRoomCode
            } else {
                TextPromptKind::CoopRoomPassword
            });
            s.text_prompt.as_mut().unwrap().buffer = if n != 8 {
                "K7M-9P2".into()
            } else {
                "example".into()
            };
        }
        if matches!(n, 10 | 22 | 23 | 28 | 30) {
            let hud = crate::coop::CoopHudSnapshot {
                active: true,
                player_count: 2,
                max_players: 4,
                lobby_name: s.cfg.coop_lobby_name.clone(),
                ..Default::default()
            };
            let rows = if matches!(n, 10 | 28 | 30) {
                let mut rows = s.panel_items();
                rows.drain(1..3);
                rows[1].label = "Leave Session".into();
                rows[1].description =
                    "Cleanly leaves the online session and removes remote players.".into();
                rows[1].action = Action::CoopLeaveLobby;
                rows[1].right = ItemRight::None;
                for it in &mut rows {
                    if it.action == Action::OpenSub(PAGES[2]) {
                        it.label = "Players & Teleport (2)".into()
                    }
                }
                if n != 30 {
                    s.pending_confirm = Some((Action::CoopLeaveLobby, Instant::now()));
                }
                rows
            } else {
                let rows = MenyooState::online_player_actions(&friend(), true, true);
                s.coop_selected_peer_id = Some(42);
                if n == 23 {
                    let action = Action::CoopBanPeer(42);
                    s.current_op = rows.iter().position(|v| v.action == action).unwrap();
                    s.pending_confirm = Some((action, Instant::now()));
                }
                rows
            };
            r.draw_online_view(&s, &rows, 0., &hud);
            s.coop_selected_peer_id = None;
            s.pending_confirm = None;
        } else {
            r.render(&s);
        }
        // A selection move can update just the old and new rows of a cached page.
        let [x, y, right, bottom] = r.canvas.dirty_rect.expect("changed preview");
        assert!(x < right && y < bottom && right <= w && bottom <= h);
        if n != 26 {
            assert_eq!([x, y, right, bottom], [0, 0, w, h]);
        }
        save(&r, frame);
        if s.text_prompt.is_some() {
            s.handle_text_input(None, false, false, true)
        }
    }
    r.set_surface_dims(1920, 1080, 1920);
    crate::i18n::set_language("en");
}

#[cfg(feature = "coop")]
#[test]
fn world_loading_is_opaque_and_partial_updates_match_a_fresh_frame() {
    use crate::coop::loading::{Stage, View};
    let _guard = crate::TEST_INPUT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().unwrap();
    let mut s = state(tmp.path());
    for (w, h, lang) in [(1920, 1080, "ru-RU"), (2560, 1080, "ru-RU"), (3840, 2160, "en-US")] {
        s.panel.pointer = None;
        s.cfg.language = lang.into();
        let mut r = MenyooRenderer::new();
        let lw = w * 1080 / h;
        r.set_surface_dims(w, h, lw);
        let mut view = View { stage: Stage::Connect, percent: 0, seconds: None, name: String::new(),
            players: 0, max: 0, ping: None };
        r.draw_loading(&s, &view);
        assert!(r.canvas.pixels.iter().all(|p| p >> 24 == 255));
        view = View { stage: Stage::Traffic, percent: 75, seconds: Some(5),
            name: if w == 1920 { "NameSession".into() } else { "Длинное название".repeat(12) },
            players: 2, max: 5, ping: Some(120) };
        r.draw_loading(&s, &view);
        let mut full = MenyooRenderer::new();
        full.set_surface_dims(w, h, lw);
        full.draw_loading(&s, &view);
        assert!(full.canvas.pixels == r.canvas.pixels);
        if std::env::var_os("SPOFY_EXPORT_WORLD").is_some() {
            std::fs::create_dir_all("dist/online-menu").unwrap();
            save(&r, w);
        }
        r.draw_loading(&s, &view);
        assert!(r.last_upload_rects().is_empty());
        let cancel = crate::menu::online_panel::cancel_join(lw as i32);
        s.panel.pointer = Some((cancel.0 + 95, cancel.cy() + 10));
        r.draw_loading(&s, &view);
        assert_ne!(r.panel_cache.key, full.panel_cache.key);
        assert!(r.panel_cache.scratch_bytes() > 0);
        if w == 1920 && std::env::var_os("SPOFY_EXPORT_WORLD").is_some() {
            save(&r, 1921);
        }
        s.panel.pointer = None;
        r.draw_loading(&s, &view);
        assert!(full.canvas.pixels == r.canvas.pixels);
    }
}

#[test]
#[ignore = "export offline startup and update states without contacting GitHub"]
fn export_startup_frames() {
    let _guard = crate::TEST_INPUT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let tmp = tempfile::tempdir().unwrap();
    let mut s = state(tmp.path());
    s.is_open = false;
    s.cfg.language = "ru-RU".into();
    let mut r = MenyooRenderer::new();
    use crate::update::Page::*;
    std::fs::create_dir_all("dist/online-menu").unwrap();
    for (n, page) in [Loaded, Offer, Error, Download, Restart, Offer].into_iter().enumerate() {
        r.set_surface_dims(1280, 720, 1920);
        r.canvas.fill_rect(0, 0, 1920, 1080, rgb(36, 38, 43));
        s.startup.page = page;
        s.startup.selected = 1;
        r.draw_startup(&s, "4.6.0", n == 1);
        save(&r, 100+n);
    }
}
