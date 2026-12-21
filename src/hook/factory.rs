//! Apply a catalog variant to the exact vehicle returned by the async spawn.
//! Preset IDs and body-part exceptions adapted from ACDevkit/Kerosene
//! src/vehpresets.cpp (MIT, see LICENSE). The game owns the parts and livery.
use super::*;

fn body_parts(preset: u32) -> &'static [u32] {
    match preset {
        0x526BC3A0 | 0x6459677B => &[
            0xD4F4F125, 0x88201601, 0xF4E59FE4, 0x44FD5428, 0x41158B4C, 0x720D918D, 0xF53E76AD,
            0xBE101AAD, 0xE2FFD230, 0x004DED54, 0x7633AF9D,
        ],
        0x691E2C3B => &[0x5CB36189, 0xF4594156],
        _ => &[],
    }
}

pub(super) fn apply(base: u64, rvas: &RvaTable, veh: u64, hash: u64, preset: u32) -> bool {
    // GTA VI 1.0.2.1: _APPLY_VEHICLE_PRESET_BY_HASH. Require the exact
    // ScriptHandle wrapper as well as a matching entry in this model's store.
    const APPLY: u64 = 0x04ab_d8e0;
    const PREFIX: [u8; 21] = [
        0x56, 0x48, 0x83, 0xec, 0x30, 0x48, 0x8b, 0x01, 0x48, 0x8b, 0x49, 0x08, 0x48, 0x89, 0x44,
        0x24, 0x20, 0x48, 0x89, 0x4c, 0x24,
    ];
    if hash == 0
        || preset == 0
        || base <= 0x10000
        || rvas.veh_mod_preset_store != 0x0a92_2f18
        || rvas.fn_get_veh_mod_comp == 0
        || read_entity_model_hash64(veh) != hash
        || trainer::safe_read::<[u8; 21]>((base + APPLY) as usize) != Some(PREFIX)
        || trainer::safe_read::<[u8; 5]>((base + APPLY + 60) as usize)
            != Some([0xe9, 0xbf, 0x82, 0xd5, 0xfe])
    {
        return false;
    }
    let Some(handle) = get_entity_script_handle(base, rvas, veh) else {
        return false;
    };
    let Some(ent_id) =
        trainer::safe_read::<u32>((veh + rvas.ped_entity_id) as usize).filter(|v| *v != 0)
    else {
        return false;
    };
    let get: extern "system" fn(u32) -> u64 =
        unsafe { std::mem::transmute((base + rvas.fn_get_veh_mod_comp) as usize) };
    let mc = get(ent_id);
    if mc <= 0x10000 {
        return false;
    }
    let Some((kit, _, _)) = collect_model_owned_veh_kits(base, rvas, hash, Some(preset))
        .into_iter()
        .next()
    else {
        return false;
    };
    let keep = body_parts(preset);
    let mut before = std::collections::HashSet::new();
    if !keep.is_empty() {
        if rvas.fn_veh_add_mod_item_native == 0 {
            return false;
        }
        before = read_veh_mod_comp_installed_set(mc, rvas);
        if before.is_empty() {
            return false;
        }
    }
    // SAFETY: the checked wrapper takes a pointer to a 16-byte handle and a u32 key.
    let apply_preset: extern "system" fn(*const trainer::ScriptHandle, u32) =
        unsafe { std::mem::transmute((base + APPLY) as usize) };
    apply_preset(&handle, preset);
    let mc = get(ent_id);
    if mc <= 0x10000 {
        return false;
    }
    if !keep.is_empty() {
        let after = read_veh_mod_comp_installed_set(mc, rvas);
        let add: extern "system" fn(*const trainer::ScriptHandle, u32) -> u8 =
            unsafe { std::mem::transmute((base + rvas.fn_veh_add_mod_item_native) as usize) };
        for part in keep {
            if before.contains(part) && !after.contains(part) {
                add(&handle, *part);
            }
        }
    }
    trainer::safe_read::<u32>((mc + 0x2e0) as usize) == Some(kit)
        || trainer::safe_read::<u32>((mc + 0x2e4) as usize) == Some(preset)
}
