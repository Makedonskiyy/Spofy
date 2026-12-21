use super::*;

#[test]
fn automatic_install_requires_an_explicit_persisted_preference() {
    use crate::config::MenyooConfig;
    assert!(!MenyooConfig::parse_ini("[settings]").auto_install_updates);
    let cfg = MenyooConfig::parse_ini("[settings]\nauto_install_updates = true\n");
    assert!(cfg.auto_install_updates);
    assert!(MenyooConfig::parse_ini(&cfg.format_ini()).auto_install_updates);
}

#[test]
fn welcome_is_opt_in_and_yields_to_menu_and_updates() {
    let _guard = crate::TEST_INPUT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut state = MenyooState::new();
    let now = Instant::now();
    NEXT_CHECK.store(u64::MAX, Relaxed);
    EVENT.store(0, Release);
    START_PENDING.store(true, Release);
    assert!(!poll(&mut state, now));
    state.cfg.startup_toast = true;
    START_PENDING.store(true, Release);
    assert!(poll(&mut state, now));
    assert_eq!(state.startup.page, Page::Loaded);
    state.is_open = true;
    assert!(!poll(&mut state, now));
    state.is_open = false;
    START_PENDING.store(true, Release);
    EVENT.store(AVAILABLE, Release);
    assert!(poll(&mut state, now));
    assert_eq!(state.startup.page, Page::Offer);
    state.startup.show(Page::Hidden, now);
}

#[test]
fn first_present_preserves_an_offer_that_arrived_during_runner_startup() {
    let _guard = crate::TEST_INPUT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut ui = Startup::default();
    let now = Instant::now();
    START_PENDING.store(false, Release);
    EVENT.store(AVAILABLE, Release);
    assert!(active());
    assert!(!ui.poll(now, true));
    assert!(ui.poll(now, false));
    assert_eq!(ui.page, Page::Offer);
    assert_eq!(EVENT.load(Acquire), 0);
    ui.show(Page::Hidden, now);
    assert!(!active());
}

#[test]
fn prompt_waits_while_busy_and_defaults_to_skip() {
    let _guard = crate::TEST_INPUT_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let mut ui = Startup::default();
    let now = Instant::now();
    ui.show(Page::Loaded, now);
    assert!(!ui.poll(now + Duration::from_secs(1), false));
    assert!(ui.poll(now + Duration::from_secs(6), false));
    assert!(!active());
    EVENT.store(AVAILABLE, Release);
    assert!(!ui.poll(now, true));
    assert!(ui.poll(now, false));
    assert!(modal());
    assert_eq!(ui.selected, 1);
    let (x, y) = (
        crate::render::active_logical_canvas_w() as i32 / 2 - 60,
        565,
    );
    ui.mouse((x, y), false, false);
    assert_eq!(
        ui.selected, 1,
        "hover must never arm keyboard or controller installation"
    );
    ui.pad(4);
    assert!(!active() && !modal());
    ui.show(Page::Error, now);
    ui.mouse((0, 0), false, true);
    assert!(!modal());
}

#[test]
fn update_controls_do_not_overlap() {
    for width in [720, 1280, 1920, 2580, 3840] {
        let (panel, buttons) = geometry(width);
        for b in buttons {
            let at = (b.0 + b.2 / 2, b.cy());
            assert!(panel.hit((b.0, b.1)) && panel.hit((b.0 + b.2 - 1, b.1 + b.3 - 1)));
            assert_eq!(buttons.iter().filter(|x| x.hit(at)).count(), 1);
        }
    }
}
