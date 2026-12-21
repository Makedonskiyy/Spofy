use super::*;

const RIGHT: u32 = 0x200;
const CHORD: u32 = 0x800 | RIGHT;
static VK: AtomicU32 = AtomicU32::new(0);
static HELD: AtomicBool = AtomicBool::new(false);
static PAD: AtomicBool = AtomicBool::new(false);
static ORDER: AtomicU8 = AtomicU8::new(PAD_ORDER_IDLE);

fn bindings(cfg: &config::MenyooConfig) -> (u32, bool) {
    let key = cfg.online_key_vk;
    let pad = cfg.pad_open_combo_mask != CHORD;
    let vk = if cfg.open_key_vk == key {
        0
    } else {
        key as u32
    };
    #[cfg(not(feature = "coop-standalone"))]
    {
        let vk = if cfg.detached_cam_hotkey_vk == key
            || cfg.waypoint_key_vk == key
            || cfg.custom_binds.contains(&key)
        {
            0
        } else {
            vk
        };
        let pad = pad
            && detached_cam_pad_combo_mask(cfg.detached_cam_pad_combo) != CHORD
            && waypoint_pad_combo_mask(cfg.waypoint_pad_combo) != CHORD;
        (vk, pad)
    }
    #[cfg(feature = "coop-standalone")]
    (vk, pad)
}
pub(super) fn configure(cfg: &config::MenyooConfig) {
    let (vk, pad) = bindings(cfg);
    VK.store(vk, Ordering::Relaxed);
    PAD.store(pad, Ordering::Relaxed);
}

pub(super) fn reserved(vk: u32) -> bool {
    if vk == 0 || vk != VK.load(Ordering::Relaxed) {
        return false;
    }
    #[cfg(not(feature = "coop-standalone"))]
    if keybinds::reserves(vk) {
        return false;
    }
    !is_spooner_or_detached_cam_active()
}
fn toggle(pad: bool) {
    let mut rt = runtime().lock().unwrap_or_else(|e| e.into_inner());
    rt.state.toggle_online(pad);
    sync_capture_flags(&rt.state);
}
pub(super) fn keyboard(blocked: bool) -> bool {
    let vk = VK.load(Ordering::Relaxed);
    let down = vk != 0 && key_down(vk as i32);
    let held = HELD.swap(down, Ordering::Relaxed);
    if !down
        || held
        || blocked
        || !reserved(vk)
        || key_down(0x10)
        || key_down(0x11)
        || key_down(0x12)
    {
        return false;
    }
    toggle(false);
    true
}
pub(super) fn pad(mask: u32, enabled: bool) -> bool {
    if !enabled
        || !PAD.load(Ordering::Relaxed)
        || mask & !CHORD != 0
        || is_spooner_or_detached_cam_active()
    {
        ORDER.store(PAD_ORDER_IDLE, Ordering::Release);
        return false;
    }
    let (active, rising) = step_pad_combo_order(&ORDER, mask, CHORD, RIGHT);
    if rising {
        toggle(true);
    }
    active || ORDER.load(Ordering::Relaxed) == PAD_ORDER_RELEASE_HOLD
}
pub(super) fn suppress(raw: u32, rb: u32, right: u32) -> bool {
    raw & right != 0
        && PAD.load(Ordering::Relaxed)
        && config::pad_open_combo_enabled()
        && (raw == rb | right || pad_order_suppresses_trigger(ORDER.load(Ordering::Acquire)))
        && !is_spooner_or_detached_cam_active()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcut_respects_custom_bindings_and_preserves_trainer_page() {
        let custom = config::MenyooConfig::parse_ini("[settings]\nonline_key=F8");
        assert_eq!(custom.online_key_vk, 0x77);
        assert_eq!(
            config::MenyooConfig::parse_ini(&custom.format_ini()).online_key_vk,
            0x77
        );
        assert_eq!(
            config::MenyooConfig::parse_ini("[settings]\nonline_key=0").online_key_vk,
            0
        );
        let mut cfg = config::MenyooConfig::default();
        assert_eq!(bindings(&cfg), (0x74, true));
        cfg.open_key_vk = 0x74;
        cfg.pad_open_combo_mask = CHORD;
        assert_eq!(bindings(&cfg), (0, false));
        let mut s = MenyooState::new();
        s.cfg.remember_last_menu = true;
        let before = s.looc_sub;
        s.toggle_online(false);
        assert!(s.online_open());
        s.toggle_online(true);
        assert!(!s.is_open);
        assert_eq!(s.looc_sub, before);
    }
}
