//! Built-in studio previews with optional local overrides. Never derive filenames from a display name:
//! multiple vehicles in the same list can share it.
use super::{PreviewKind, PreviewSpec};
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

type Image = (usize, usize, Vec<u32>);
type Pack = zip::ZipArchive<std::io::BufReader<std::fs::File>>;

pub(super) fn model_id(spec: &PreviewSpec) -> Option<u64> {
    let hex = spec.hash_hex.strip_prefix("0x").unwrap_or(&spec.hash_hex);
    if spec.kind != PreviewKind::Vehicle
        || hex.len() != 16
        || !hex.bytes().all(|c| c.is_ascii_hexdigit())
    {
        return None;
    }
    u64::from_str_radix(hex, 16).ok().filter(|id| *id != 0)
}

#[derive(Default)]
pub(super) struct VehicleImages {
    root: PathBuf,
    pack: Option<Pack>,
    current: Option<(PreviewKind, String, String, Option<Image>)>,
}

fn read_pack(root: &Path) -> Option<Pack> {
    let file = std::fs::File::open(root.join("previews.zip")).ok()?;
    if file.metadata().ok()?.len() > 32 << 20 {
        return None;
    }
    let pack = zip::ZipArchive::new(std::io::BufReader::new(file)).ok()?;
    (pack.len() <= 2048).then_some(pack)
}

// Only the selected image is decoded. Each sorted index stays in read-only DLL data.
static VEHICLE_ART: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/vehicles.bin"));

static WEAPON_ART: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/weapons.bin"));

fn embedded_image(kind: PreviewKind, id: u64) -> Option<&'static [u8]> {
    let (art, count) = match kind {
        PreviewKind::Vehicle => (VEHICLE_ART, 327),
        PreviewKind::Weapon => (WEAPON_ART, 113),
        _ => return None,
    };
    let index = art.get(..count * 16)?.as_chunks::<16>().0;
    let pos = index
        .binary_search_by_key(&id, |row| u64::from_le_bytes(row[..8].try_into().unwrap()))
        .ok()?;
    let row = index[pos];
    let start = u32::from_le_bytes(row[8..12].try_into().ok()?) as usize;
    let size = u32::from_le_bytes(row[12..].try_into().ok()?) as usize;
    art.get(start..start.checked_add(size)?)
}

fn decode(input: impl Read) -> Option<Image> {
    const LIMIT: u64 = 4 << 20;
    let mut bytes = Vec::new();
    if input.take(LIMIT + 1).read_to_end(&mut bytes).ok()? as u64 > LIMIT {
        return None;
    }
    let mut decoder = image_webp::WebPDecoder::new(Cursor::new(bytes)).ok()?;
    decoder.set_memory_limit(16 << 20);
    let (w, h) = decoder.dimensions();
    if decoder.is_animated() || !(1..=1920).contains(&w) || !(1..=1080).contains(&h) {
        return None;
    }
    let mut buf = vec![0; decoder.output_buffer_size()?];
    decoder.read_image(&mut buf).ok()?;
    let pixels = buf
        .chunks_exact(if decoder.has_alpha() { 4 } else { 3 })
        .map(|c| {
            let a = u32::from(c.get(3).copied().unwrap_or(255));
            let premul = |v: u8| (u32::from(v) * a + 127) / 255;
            (a << 24) | (premul(c[0]) << 16) | (premul(c[1]) << 8) | premul(c[2])
        })
        .collect();
    Some((w as usize, h as usize, pixels))
}

impl VehicleImages {
    fn local_image(&mut self, kind: PreviewKind, stem: &str) -> Option<Image> {
        if stem.is_empty()
            || !stem
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        {
            return None;
        }
        let name = format!("{stem}.webp");
        let relative = format!("Previews/{}/{name}", kind.folder());
        if let Ok(file) = std::fs::File::open(self.root.join(&relative))
            && let Some(img) = decode(file)
        {
            return Some(img);
        }
        let pack = self.pack.as_mut()?;
        // Never extract archive members or execute any files from a pack.
        let relative = relative.as_bytes();
        let mut matches = pack.file_names_raw().enumerate().filter(|(_, s)| {
            *s == relative || s.strip_suffix(relative).is_some_and(|p| p.ends_with(b"/"))
        });
        let (index, _) = matches.next()?;
        if matches.next().is_some() {
            return None;
        }
        drop(matches);
        let options = zip::read::ZipReadOptions::new().enforce_header_consistency(true);
        let entry = pack.by_index_with_options(index, options).ok()?;
        if !entry.is_file() || entry.size() > 4 << 20 {
            return None;
        }
        decode(entry)
    }

    pub(super) fn resolve(
        &mut self,
        root: &Path,
        kind: PreviewKind,
        hash: &str,
        slug: &str,
    ) -> Option<(usize, usize, &[u32])> {
        if self.root != root || self.current.is_none() {
            self.pack = read_pack(root);
            self.root = root.to_path_buf();
            self.current = None;
        }
        if !self
            .current
            .as_ref()
            .is_some_and(|(k, h, s, _)| *k == kind && h == hash && s == slug)
        {
            let hex = hash
                .strip_prefix("0x")
                .or_else(|| hash.strip_prefix("0X"))
                .unwrap_or(hash)
                .to_ascii_lowercase();
            let image = self
                .local_image(kind, &hex)
                .or_else(|| if hex.contains('_') || (kind == PreviewKind::Prop && !hex.is_empty()) {None} else {self.local_image(kind, slug)})
                .or_else(|| {
                    let digits = match kind {
                        PreviewKind::Vehicle => 16,
                        PreviewKind::Weapon => 8,
                        _ => return None,
                    };
                    if hex.len() != digits || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                        return None;
                    }
                    decode(embedded_image(kind, u64::from_str_radix(&hex, 16).ok()?)?)
                });
            self.current = Some((kind, hash.into(), slug.into(), image));
        }
        self.image()
    }

    pub(super) fn image(&self) -> Option<(usize, usize, &[u32])> {
        let (w, h, pixels) = self.current.as_ref()?.3.as_ref()?;
        Some((*w, *h, pixels))
    }
}

#[test]
#[cfg(not(feature = "coop-standalone"))]
fn all_embedded_catalog_images_decode_without_user_files() {
    if VEHICLE_ART.is_empty() && option_env!("SPOFY_REQUIRE_PREVIEWS").is_none() {
        return; // bare development checkout without prepared artwork
    }
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    assert!(embedded_image(PreviewKind::Vehicle, 0).is_none());
    assert!(embedded_image(PreviewKind::Vehicle, u64::MAX).is_none());
    let catalog: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../config/names.json")).unwrap();
    let mut images = VehicleImages::default();
    let names = catalog["vehicles"].as_object().unwrap();
    assert!(!names.is_empty());
    for name in names.keys() {
        let id = u64::from_str_radix(name.trim_start_matches("0x"), 16).unwrap();
        let (w, h, pixels) = images
            .resolve(root, PreviewKind::Vehicle, &format!("{id:016x}"), "")
            .unwrap_or_else(|| panic!("Missing image for {name}"));
        assert_eq!(pixels.len(), w * h);
    }
    for row in WEAPON_ART[..113 * 16].chunks_exact(16) {
        let id = u64::from_le_bytes(row[..8].try_into().unwrap());
        let hash = format!("{id:08x}");
        let (w, h, px) = images
            .resolve(root, PreviewKind::Weapon, &hash, "")
            .unwrap();
        assert_eq!(px.len(), w * h);
        assert!(images.resolve(root, PreviewKind::Prop, &hash, "").is_none());
    }
}

// Numerical observations for unambiguous base models only.
// https://www.gtabase.com/gta-6/vehicles/ — speed is a rating, not km/h.
// Store by game ID, never by row position or by fuzzy model family.
pub(crate) struct Stats {
    pub speed: u8,
    pub price: Option<u32>,
    pub road: u16,
    pub offroad: u16,
    pub seats: u8,
}

pub(crate) fn stats(spec: &PreviewSpec) -> Option<Stats> {
    let (speed, price, road, offroad, seats) = match model_id(spec)? {
        0x074c429dde950bc5 => (71, 10500, 796, 121, 2), // Nagasaki SFB 1000
        0x090032e09079f6fe => (40, 0, 406, 352, 6),     // Bravado Bison 1800
        0x1e4c5b339626c217 => (78, 28400, 705, 240, 2), // Bravado Gauntlet Hellfire
        0x233129ad7f008ccf => (53, 0, 576, 352, 4),     // Pfister Astron
        0x2334ad44ed971ff4 => (67, 31750, 662, 243, 4), // Benefactor Schutzen
        0x23c17ee8ed35894a => (53, 0, 576, 370, 2),     // Obey 8F Drafter
        0x30034415462a23e1 => (66, 28750, 627, 272, 2), // Declasse Vigero ZX Convertible
        0x303fce14bf767611 => (69, 9150, 771, 120, 2),  // Principe Alvino V1
        0x321b763d05866bad => (65, 23000, 622, 369, 2), // Übermacht Cypher
        0x3cbd42c50f146e14 => (2, 0, 17, 31, 1),        // Maibatsu Boomazoom
        0x3e06c57806fdecd2 => (44, 0, 412, 291, 4),     // Karin Asterope GZ
        0x3e44c05a19e2ebbd => (16, 0, 159, 316, 4),     // Hauners APC
        0x3e6c5cf47eb6609d => (64, 5400, 726, 117, 2),  // Principe Lectro
        0x40992ee4e6b8203d => (53, 0, 540, 441, 4),     // Gallivanter Baller ST-D
        0x4892be1f9e76de37 => (60, 0, 611, 279, 2),     // Bravado Banshee
        0x4987c27afc041e6d => (28, 0, 276, 144, 4),     // Interstate Ambulance
        0x53a3f4ae497e0c3b => (78, 66250, 781, 239, 2), // Piccia Furia
        0x72d7bf7ed381ca0c => (63, 10750, 631, 283, 2), // Vapid Dominator GT
        0x736d06980a834213 => (67, 8750, 750, 120, 2),  // Nagasaki Carbon RS
        0x81bdc927ee9c8d03 => (42, 0, 427, 355, 6),     // Bravado Bison
        0x81c17fd1616d25f4 => (43, 0, 431, 296, 2),     // Declasse Akane
        0x8f3af4a6d6096ae5 => (35, 0, 372, 315, 4),     // Bravado Bison 3800
        0x910b1f8191b0be04 => (65, 28550, 661, 394, 4), // Ocelot Jugular
        0x94a0ad092c470c9d => (36, 0, 457, 146, 1),     // LCC Avarus
        0x96ced66c211414ed => (43, 0, 467, 367, 4),     // Vapid Aleutian
        0x96f79e5e3405b7e9 => (70, 28150, 707, 238, 2), // Invetero Coquette D10
        0x98616824b640027a => (87, 100000, 824, 286, 2), // Truffade Thrax
        0xab50f48174204e80 => (63, 28300, 657, 236, 2), // Grotti Carbonizzare
        0xac66da55bed1eb5f => (51, 0, 533, 423, 4),     // Gallivanter Baller
        0xbbe573f0b7da49a8 => (63, 6250, 744, 120, 2),  // Dinka Double-T
        0xc5dfeb180225a12a => (76, 38750, 748, 284, 2), // Pegassi Tempesta
        0xd97cb42a0c5cc67d => (62, 31400, 650, 316, 2), // Ascot Paragon
        0xda58f0e6efc40711 => (46, 0, 499, 333, 4),     // Obey Animus
        0xe2db600c92ac9f01 => (75, 87400, 749, 301, 2), // Granforma Zorrusso
        0xeebae6ad3830e800 => (21, 0, 188, 122, 16),    // Whiffler Airport Bus
        0xefbde46d13a6e565 => (26, 0, 276, 189, 4),     // Brute Boxville
        0xf061c09618df81f2 => (77, 31250, 780, 240, 2), // Pfister Comet S2
        0xf2126b1fe8e6e83c => (67, 27750, 636, 445, 4), // Coil Raiden
        0xf2ae22b4ff884488 => (42, 0, 385, 253, 2),     // Bravado Bogan
        0xf5ccdb992ca0bfd0 => (5, 0, 38, 83, 2),        // HVY Airtug
        0xf6a2671db763f034 => (36, 0, 411, 322, 4),     // Karin Allander
        0xfc18ef4cce88602d => (75, 40650, 762, 270, 2), // Grotti Itali RSX
        0xfd47a5ec186f2e11 => (70, 14750, 616, 373, 4), // Albany V-STR
        0xfda9bea1d416f987 => (20, 0, 283, 516, 2),     // Mer-Can Blast
        _ => return None,
    };
    Some(Stats {
        speed,
        price: (price > 0).then_some(price),
        road,
        offroad,
        seats,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn variant_stats_never_fall_back_to_the_display_name() {
        let mut spec = PreviewSpec {
            kind: PreviewKind::Vehicle,
            title: "Truffade Thrax".into(),
            subtitle: String::new(),
            badge: String::new(),
            exact_slug: "truffade_thrax".into(),
            category_slug: "super".into(),
            hash_hex: "98616824b640027a".into(),
        };
        let row = stats(&spec).unwrap();
        assert_eq!((row.speed, row.price), (87, Some(100_000)));
        spec.hash_hex = "98616824b640027b".into();
        assert!(stats(&spec).is_none());
    }

    #[test]
    fn exact_webp_only_and_no_archive_extraction() {
        let dir = tempfile::tempdir().unwrap();
        let mut pack =
            zip::ZipWriter::new(std::fs::File::create(dir.path().join("previews.zip")).unwrap());
        pack.start_file(
            "Previews/vehicles/1234567890abcdef.webp",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        let mut image = Vec::new();
        image_webp::WebPEncoder::new(&mut image)
            .encode(&[10, 20, 30], 1, 1, image_webp::ColorType::Rgb8)
            .unwrap();
        pack.write_all(&image).unwrap();
        pack.finish().unwrap();
        let mut cache = VehicleImages::default();
        assert!(
            cache
                .resolve(dir.path(), PreviewKind::Vehicle, "0000000000000001", "")
                .is_none()
        );
        let img = cache
            .resolve(dir.path(), PreviewKind::Vehicle, "1234567890abcdef", "")
            .unwrap();
        assert_eq!(img, (1, 1, &[0xff0a141e][..]));
        assert!(!dir.path().join("Previews").exists());
        assert!(decode(&b"bad"[..]).is_none());
        drop(cache);

        // Change just the local header, keeping the central directory intact.
        let path = dir.path().join("previews.zip");
        let mut bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[30..38], b"Previews");
        bytes[30] = b'X';
        std::fs::write(path, bytes).unwrap();
        let mut cache = VehicleImages::default();
        assert!(
            cache
                .resolve(dir.path(), PreviewKind::Vehicle, "1234567890abcdef", "")
                .is_none()
        );
    }
}
