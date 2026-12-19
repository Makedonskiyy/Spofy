use super::*;
use std::f32::consts::PI;

fn draw_case(r: &mut MenyooRenderer, cfg: &MenyooConfig, index: usize) {
    let w = r.canvas.logical_w() as f32;
    r.canvas.clear();
    r.canvas.reset_dirty();
    let (name, session, ms, players, cap, public, host, hp, wanted, dist) = match index {
        0 => (
            "Garten",
            "NameSession",
            Some(120),
            2,
            2,
            false,
            true,
            100,
            0,
            15.,
        ),
        1 => (
            "Саша",
            "Вечерняя поездка",
            Some(38),
            4,
            8,
            true,
            false,
            63,
            2,
            42.,
        ),
        2 => (
            "Мира",
            "Ночная смена",
            Some(198),
            3,
            4,
            false,
            true,
            19,
            5,
            157.,
        ),
        3 => ("Davis", "Free Ride", None, 1, 8, true, true, 100, 0, 0.),
        4 => (
            "Александр_ОченьДлинныйНикнейм_Супердлинный_Имя_123456789",
            "Самое длинное название сессии, которое не должно сдвинуть счётчик игроков и индикатор пинга за пределы экрана",
            Some(u32::MAX),
            64,
            64,
            false,
            false,
            41,
            6,
            999999.,
        ),
        5 => (
            "Mika",
            "Pacific Drive",
            Some(74),
            6,
            8,
            false,
            false,
            85,
            1,
            71.,
        ),
        6 => (
            "Luka",
            "Nachtfahrt",
            Some(75),
            2,
            16,
            true,
            false,
            100,
            0,
            15.,
        ),
        7 => (
            "林海",
            "夜间巡游",
            Some(149),
            8,
            16,
            true,
            true,
            80,
            3,
            200.,
        ),
        8 => (
            "İpek",
            "Gece sürüşü",
            Some(150),
            6,
            8,
            false,
            true,
            100,
            0,
            7.,
        ),
        9 => (
            "Доминик",
            "Свободный заезд",
            Some(46),
            4,
            8,
            false,
            true,
            100,
            0,
            20.,
        ),
        10 => (
            "Nico",
            "Sunset Run",
            Some(55),
            8,
            8,
            true,
            false,
            100,
            2,
            84.,
        ),
        11 => (
            "Garten",
            "Ночная поездка",
            Some(120),
            5,
            8,
            false,
            true,
            100,
            0,
            15.,
        ),
        12 => (
            "Гость",
            "Большая сессия",
            Some(92),
            64,
            64,
            true,
            false,
            100,
            0,
            21.,
        ),
        13 => ("Алекс", "Погоня", Some(61), 2, 4, true, false, 79, 4, 126.),
        14 => ("Лео", "Маяк", Some(53), 2, 4, false, false, 92, 0, 27.),
        15 => (
            "Léa",
            "Côte d’Azur",
            Some(47),
            2,
            2,
            false,
            true,
            100,
            0,
            98.,
        ),
        16 => ("Álvaro", "Bahía", Some(86), 2, 8, true, false, 100, 0, 73.),
        17 => ("Giulia", "Porto", Some(28), 2, 4, false, false, 100, 0, 2.),
        18 => ("João", "São Paulo", Some(106), 4, 8, true, true, 87, 0, 39.),
        19 => (
            "晴天",
            "夜間漫遊",
            Some(68),
            4,
            8,
            true,
            false,
            100,
            1,
            123.,
        ),
        _ => unreachable!(),
    };
    let mut hud = CoopHudSnapshot {
        active: true,
        mode: if host {
            COOP_MODE_HOST
        } else {
            COOP_MODE_CLIENT
        },
        player_count: players,
        max_players: cap,
        lobby_name: session.into(),
        is_public: public,
        rtt_ms: ms,
        ..Default::default()
    };
    r.draw_coop_session_pill_from_hud(&hud, cfg);
    let rect = r.canvas.dirty_rect.unwrap();
    assert!(
        (rect[0] + rect[2]).abs_diff(r.canvas.phys_w) <= 6,
        "off center {rect:?}"
    );
    assert!(rect[1] > 0 && rect[3] <= r.canvas.phys_h / 15);
    r.canvas.commit_dirty_region();
    if index == 3 {
        return;
    }
    if index == 9 || index == 12 {
        hud.scoreboard = (0..players)
            .map(|i| CoopScoreboardRow {
                peer_id: i as u32 + 1,
                name: if index == 12 {
                    format!("Игрок_{i:02}_ДлинноеИмя")
                } else {
                    ["Алиса", "Garten", "Никита", "Доминик"][i].into()
                },
                rtt_ms: [46, 120, 186, 0][i % 4],
                is_local: i == 0,
                is_host: i == 0,
                is_dead: i % 4 == 2,
                is_passive: i % 4 == 3,
                kills: i as u32,
                deaths: (i % 4) as u32,
                ..Default::default()
            })
            .collect();
        r.draw_coop_quick_player_list(&hud, cfg);
    }
    if index == 9 {
        let prompt = crate::menu::TextPrompt {
            kind: crate::menu::TextPromptKind::CoopChat,
            title: String::new(),
            hint: String::new(),
            buffer: "Уже еду".into(),
        };
        let feed = [CoopKillfeedEntry {
            feed_kind: CoopFeedKind::PeerJoined,
            victim_name: "Алиса".into(),
            alpha: 1.,
            ..Default::default()
        }];
        let bottom = r.draw_coop_feed_bottom_left(&feed, cfg, 844).unwrap();
        let top = r.draw_coop_inline_chat_prompt(&prompt, cfg, 0., bottom - 6);
        let chat = [
            CoopChatMessage {
                sender: "Garten".into(),
                text: "Встречаемся у маяка?".into(),
                alpha: 0.8,
            },
            CoopChatMessage {
                sender: "Алиса".into(),
                text: "Да, на парковке.".into(),
                alpha: 1.,
            },
        ];
        r.draw_coop_live_chat_list(&chat, cfg, Some(top));
        r.draw_coop_session_banner("Новый хост · Алиса", cfg);
    }
    let mut bottom = 0;
    if index == 10 {
        bottom = r.draw_coop_party_hud_snapshot(
            &CoopPartyHudSnapshot {
                race_phase: RACE_PHASE_COUNTDOWN,
                race_banner: Some("3".into()),
                race_standings: ["Nico", "Marco", "Luka"]
                    .iter()
                    .enumerate()
                    .map(|(i, name)| RaceStanding {
                        peer_id: i as u32 + 1,
                        rank: (i + 1) as _,
                        name: name.to_string(),
                        dist_to_finish_m: 120. + i as f32 * 32.,
                        finished: false,
                        elapsed_ms: 0,
                    })
                    .collect(),
                ..Default::default()
            },
            cfg,
        );
    }
    if index == 14 {
        hud.mission_objective_feed = Some(MissionFeedSnapshot {
            body: "Доберитесь до маяка".into(),
            ..Default::default()
        });
        hud.mission_subtitle_feed = Some(MissionFeedSnapshot {
            line1: "Лео".into(),
            body: "Я подожду у причала.".into(),
            ..Default::default()
        });
        r.draw_coop_story_feed_strip(&hud, cfg);
        bottom = r.draw_coop_party_hud_snapshot(
            &CoopPartyHudSnapshot {
                story_active: true,
                story_has_objective: true,
                ..Default::default()
            },
            cfg,
        );
    }
    if index == 18 {
        bottom = r.draw_coop_party_hud_snapshot(
            &CoopPartyHudSnapshot {
                tag_active: true,
                tag_it_name: "João".into(),
                tag_rem_secs: 92,
                ..Default::default()
            },
            cfg,
        );
    }
    let tag =
        |label: &str, x: f32, y: f32, hp: u8, stars: u8, dist: f32, passive: bool| CoopNametag {
            label: label.into(),
            screen_x: w * x,
            screen_y: y,
            distance_m: dist,
            health_pct: hp,
            is_dead: hp == 0,
            is_passive: passive,
            wanted_level: stars,
            ..Default::default()
        };
    let mut tags = vec![tag(name, 0.5, 480., hp, wanted, dist, false)];
    if index == 5 {
        tags.push(tag("Sam", 0.5, 480., 100, 0, 72., true));
        tags.push(tag("Robin", 0.5, 480., 0, 0, 73., false));
    }
    if index == 11 {
        tags.clear();
        for (i, (hp, stars)) in [(100, 0), (75, 0), (20, 2), (68, 5), (100, 0), (0, 0)]
            .into_iter()
            .enumerate()
        {
            tags.push(tag(
                name,
                0.5,
                330. + i as f32 * 80.,
                hp,
                stars,
                15.,
                i == 4,
            ));
        }
    }
    if matches!(index, 15 | 16) {
        tags.clear();
    }
    let roster = matches!(index, 9 | 12).then(|| MenyooRenderer::roster_rect(&hud));
    let before = (index == 12).then(|| r.canvas.pixels.clone());
    r.draw_world_tags(&tags, cfg, roster);
    let marker = |label: &str, x: f32, y: f32, angle: f32| CoopCompassMarker {
        label: label.into(),
        screen_x: x,
        screen_y: y,
        kind: CompassMarkerKind::Peer,
        arrow_angle_rad: angle,
        distance_m: 400.,
        on_screen: false,
    };
    let mut markers = vec![
        marker(if index == 0 { "Garten" } else { "Max" }, 46., 540., PI),
        marker(
            if index == 0 { "Garten" } else { "Rico" },
            w - 46.,
            540.,
            0.,
        ),
    ];
    match index {
        9 => {
            markers.remove(0);
        }
        14 => {
            markers.remove(0);
            markers[0].kind = CompassMarkerKind::StoryObjective;
        }
        15 => markers = vec![marker(name, 46., 540., PI)],
        16 => markers = vec![marker(name, w - 46., 540., 0.)],
        17 => markers.clear(),
        _ => {}
    }
    if index == 4 || index == 5 {
        markers.push(marker(name, 46., 540., PI));
        markers.push(marker("Лео", w - 46., 540., 0.));
        markers.push(marker("Север", w * 0.5, 30., -PI * 0.5));
        markers.push(marker("Юг", w * 0.5, 1060., PI * 0.5));
    }
    if index == 10 {
        markers[1].kind = CompassMarkerKind::RaceFinish;
    }
    r.draw_coop_compass_list_clamped(&markers, cfg, bottom, 836, &[], roster);
    if let Some(before) = before {
        let [l, t, right, b] = roster.unwrap();
        for y in t..b {
            let start = y as usize * r.canvas.phys_w;
            let range = start + l as usize..start + right as usize;
            assert!(
                before[range.clone()] == r.canvas.pixels[range],
                "label over roster"
            );
        }
    }
}

#[test]
fn latency_boundaries_and_extreme_values() {
    for (ms, color) in [
        (None, IDLE),
        (Some(0), GREEN),
        (Some(74), GREEN),
        (Some(75), YELLOW),
        (Some(120), YELLOW),
        (Some(149), YELLOW),
        (Some(150), RED),
        (Some(u32::MAX), RED),
    ] {
        assert_eq!(accent(ms), color);
    }
    assert_eq!(ping_text(Some(u32::MAX), "мс"), "9999+мс");
    assert_eq!(ping_text(None, "ms"), "—");
    assert_eq!(
        count(&CoopHudSnapshot {
            player_count: usize::MAX,
            max_players: 255,
            ..Default::default()
        }),
        "64/64"
    );
    assert_eq!(peer_name("[IT] [PC] Garten • 25m"), "Garten");
}

#[test]
fn session_can_fit_all_locales_and_surface_scales() {
    let _guard = crate::TEST_INPUT_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let mut r = MenyooRenderer::new();
    let mut cfg = MenyooConfig::default();
    for bold in [true, false] {
        let handle = r.text.font(LABEL, 19, bold, true);
        assert!(r.text.face_supports_cyrillic(handle));
        assert!(
            r.text.face_matches(handle, "Inter") || r.text.face_matches(handle, "Inter Medium")
        );
    }
    for (w, h, lw) in [(1920, 1080, 1920), (3440, 1440, 2580), (3840, 2160, 1920)] {
        r.set_surface_dims(w, h, lw);
        for lang in [
            "ru-RU", "en-US", "pt-BR", "zh-CN", "zh-TW", "de-DE", "it-IT", "fr-FR", "es-ES",
            "tr-TR",
        ] {
            cfg.language = lang.into();
            draw_case(&mut r, &cfg, 4);
            let d = r.canvas.dirty_rect.unwrap();
            assert!(
                d[0] > 0 && d[2] < w && d[1] > 0 && d[3] < h,
                "{lang}: {d:?}"
            );
        }
    }
    r.set_surface_dims(1920, 1080, 1920);
}

// A repeatable snapshot generator. No game, network, or DirectX device required.
#[test]
#[ignore = "writes PNGs for the local web gallery"]
fn export_online_gallery() {
    let _guard = crate::TEST_INPUT_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let mut r = MenyooRenderer::new();
    for (i, language) in [
        "en-US", "ru-RU", "ru-RU", "en-US", "ru-RU", "en-US", "de-DE", "zh-CN", "tr-TR", "ru-RU",
        "en-US", "ru-RU", "ru-RU", "ru-RU", "ru-RU", "fr-FR", "es-ES", "it-IT", "pt-BR", "zh-TW",
    ]
    .iter()
    .enumerate()
    {
        let (w, h, lw) = match i {
            5 => (3440, 1440, 2580),
            6 | 13 => (2560, 1440, 1920),
            4 => (3840, 2160, 1920),
            _ => (1920, 1080, 1920),
        };
        r.set_surface_dims(w, h, lw);
        let mut cfg = MenyooConfig::default();
        cfg.language = language.to_string();
        draw_case(&mut r, &cfg, i);
        let mut rgba = Vec::with_capacity(w * h * 4);
        for &px in &r.canvas.pixels {
            let a = px >> 24;
            if a == 0 {
                rgba.extend_from_slice(&[0; 4]);
                continue;
            }
            let unpremul = |shift: u32| ((((px >> shift) & 255) * 255 + a / 2) / a).min(255) as u8;
            rgba.extend_from_slice(&[unpremul(16), unpremul(8), unpremul(0), a as u8]);
        }
        let path = std::path::PathBuf::from(format!("target/online-hud/{i:02}.png"));
        crate::previews::write_rgba_png(&path, w as u32, h as u32, &rgba).unwrap();
    }
    r.set_surface_dims(1920, 1080, 1920);
}
