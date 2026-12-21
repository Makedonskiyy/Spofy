//! Offline additions to the live 1.0.2.1 catalogs. Source data adapted from
//! ACDevkit/Kerosene (0fc654d9e759595af89479eea26faaaafe138d46), data/{vehicles,
//! weapons,objects}.txt, MIT, see LICENSE. Model keys are the low 64 bits of
//! MurmurHash3 x64_128 of the lowercase model name (seed zero), precomputed.
//! Keep base and preset identities separate. Artwork is never a filter.
use crate::trainer::{CheatVehicleEntry, PropCatalogEntry, WeaponCatalogEntry};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

fn rows<const N: usize>(text: &'static str) -> impl Iterator<Item = [&'static str; N]> {
    text.lines().map(|line| {
        let mut fields = line.split('\t');
        let row = std::array::from_fn(|_| fields.next().expect("bundled catalog column"));
        debug_assert!(fields.next().is_none());
        row
    })
}
fn id(s: &str) -> u32 {
    u32::from_str_radix(s, 16).expect("catalog ID")
}
fn model(s: &str) -> u64 {
    u64::from_str_radix(s, 16).expect("catalog model")
}

pub(crate) fn vehicles(mut live: Vec<CheatVehicleEntry>) -> Vec<CheatVehicleEntry> {
    let mut seen = HashSet::new();
    live.retain(|v| v.preset == 0 && seen.insert(v.hash64));
    let mut bases: HashMap<_, _> = live
        .iter()
        .enumerate()
        .map(|(i, v)| (v.hash64, i))
        .collect();
    for [key, spawn, category, name] in rows(include_str!("catalog/vehicles.tsv")) {
        let hash64 = model(key);
        if let Some(&i) = bases.get(&hash64) {
            let v = &mut live[i];
            if !v.has_display_name {
                v.name = name.into();
                v.has_display_name = true;
            }
            if v.model_name.is_empty() || v.model_name == v.name {
                v.model_name = spawn.into();
            }
        } else {
            bases.insert(hash64, live.len());
            live.push(CheatVehicleEntry {
                hash64,
                name: name.into(),
                model_name: spawn.into(),
                category: category.into(),
                has_display_name: true,
                preset: 0,
            });
        }
    }
    for [key, preset, category, name] in rows(include_str!("catalog/variants.tsv")) {
        let hash64 = model(key);
        let Some(&i) = bases.get(&hash64) else {
            continue;
        };
        live.push(CheatVehicleEntry {
            hash64,
            name: name.into(),
            model_name: live[i].model_name.clone(),
            category: category.into(),
            has_display_name: true,
            preset: id(preset),
        });
    }
    live.sort_by(|a, b| (&a.category, &a.name).cmp(&(&b.category, &b.name)));
    live
}

pub(crate) fn objects(mut live: Vec<PropCatalogEntry>) -> Vec<PropCatalogEntry> {
    let mut seen = HashSet::new();
    live.retain(|p| seen.insert(p.hash64));
    let index: HashMap<_, _> = live
        .iter()
        .enumerate()
        .map(|(i, p)| (p.hash64, i))
        .collect();
    for [key, category, spawn] in rows(include_str!("catalog/objects.tsv")) {
        let hash64 = model(key);
        if let Some(&i) = index.get(&hash64) {
            if live[i].name.contains("[0x") {
                live[i].name = format!("{category} / {spawn}");
            } else if !live[i].name.to_ascii_lowercase().contains(spawn) {
                live[i].name.push_str(" / ");
                live[i].name.push_str(spawn);
            }
        } else {
            live.push(PropCatalogEntry {
                hash64,
                name: format!("{category} / {spawn}"),
            });
        }
    }
    live
}

pub(crate) fn weapons(mut live: Vec<WeaponCatalogEntry>) -> Vec<WeaponCatalogEntry> {
    let index: HashMap<_, _> = live
        .iter()
        .enumerate()
        .map(|(i, w)| (w.hash32, i))
        .collect();
    for [key, kind, name] in rows(include_str!("catalog/weapons.tsv")) {
        let hash32 = id(key);
        if let Some(&i) = index.get(&hash32) {
            let w = &mut live[i];
            if !w.has_display_name {
                w.name = name.into();
                w.has_display_name = true;
            } else if w.model_name.is_empty() && w.name != name {
                w.model_name = name.into();
            }
            continue;
        }
        // Never feed unverified items to Give All, loadouts or the random weapon pool.
        if matches!(kind, "Hidden & Unused" | "Story & NPC Versions") {
            continue;
        }
        let category = match kind {
            "Pistols" | "Revolvers" => "Pistols & Sidearms",
            "SMGs" => "SMGs",
            "Rifles" | "Sniper Rifles" | "Assault Rifles" | "Machine Guns" => "Rifles & Snipers",
            "Shotguns" => "Shotguns",
            "Bats, Clubs & Tools" | "Knives & Blades" => "Melee",
            "Gadgets" | "Sports & Toys" => "Props & Toys",
            _ => "Heavy & Throwables",
        };
        live.push(WeaponCatalogEntry {
            hash32,
            name: name.into(),
            model_name: kind.into(),
            category: category.into(),
            has_display_name: true,
            award_hash32: 0,
            ammo_hash32: 0,
            ammo_award_hash32: 0,
            ammo_types: 0,
            is_firearm: false,
            in_inv_db: false,
            free_award: false,
            cat_direct_ok: false,
            has_degradation: false,
        });
    }
    live
}

pub(crate) struct Part {
    pub weapon: u32,
    pub item: u32,
    pub slot: u32,
    pub name: &'static str,
}

pub(crate) fn parts() -> &'static [Part] {
    static PARTS: OnceLock<Vec<Part>> = OnceLock::new();
    PARTS.get_or_init(|| {
        rows(include_str!("catalog/parts.tsv"))
            .map(|[weapon, item, slot, name]| Part {
                weapon: id(weapon),
                item: id(item),
                slot: id(slot),
                name,
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_identity_and_coverage() {
        let cars = vehicles(Vec::new());
        assert_eq!(cars.iter().filter(|v| v.preset == 0).count(), 327);
        assert_eq!(cars.iter().filter(|v| v.category == "Police").count(), 42);
        assert_eq!(
            cars.iter()
                .map(|v| (v.hash64, v.preset))
                .collect::<HashSet<_>>()
                .len(),
            389
        );
        assert!(
            cars.iter()
                .any(|v| v.model_name == "buffalo6" && v.preset == 0x845C4327)
        );
        assert_eq!(vehicles(cars).len(), 389);
        let props = objects(Vec::new());
        assert_eq!(
            props.iter().map(|p| p.hash64).collect::<HashSet<_>>().len(),
            4760
        );
        assert_eq!(objects(props).len(), 4760);
        let guns = weapons(Vec::new());
        assert_eq!(weapons(guns).len(), 113);
        assert_eq!(parts().len(), 130);
        let selectable: HashSet<_> = weapons(Vec::new()).into_iter().map(|w| w.hash32).collect();
        assert!(parts().iter().all(|p| selectable.contains(&p.weapon)));
        let bases: HashSet<_> = rows(include_str!("catalog/weapons.tsv"))
            .map(|[key, _, _]| id(key))
            .collect();
        assert!(
            parts()
                .iter()
                .all(|p| bases.contains(&p.weapon) && p.item != 0 && p.slot != 0)
        );
    }
}
