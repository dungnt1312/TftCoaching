//! Embedded icon pack → cache: writes only wanted icons the cache lacks, never overwrites, skips
//! strange / path-traversal names, non-PNG data and a malformed tail.

use tft_core::icon_cache::{IconKind, icon_path};
use tft_core::icon_seed_bundle::{PACK_MAGIC, seed_from_pack};

const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 1, 2, 3];

fn entry(pack: &mut Vec<u8>, name: &str, data: &[u8]) {
    pack.extend_from_slice(&(name.len() as u16).to_le_bytes());
    pack.extend_from_slice(name.as_bytes());
    pack.extend_from_slice(&(data.len() as u32).to_le_bytes());
    pack.extend_from_slice(data);
}

#[test]
fn seeds_wanted_missing_icons_safely() {
    let root = std::env::temp_dir().join(format!("tft-seed-pack-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    // SAFETY: this test binary has a single test, so no other thread reads the env meanwhile.
    unsafe { std::env::set_var("TFT_CACHE_DIR", root.join("cache")) };

    let cached = icon_path(IconKind::Item, "sword");
    std::fs::create_dir_all(cached.parent().unwrap()).unwrap();
    std::fs::write(&cached, b"cached-sword").unwrap();

    let mut pack = PACK_MAGIC.to_vec();
    entry(&mut pack, "champions/tft_ahri.png", PNG); // wanted, missing → written
    entry(&mut pack, "items/sword.png", PNG); // wanted, cached → kept
    entry(&mut pack, "champions/tft_old.png", PNG); // not wanted → skipped
    entry(&mut pack, "../evil.png", PNG); // traversal → skipped
    entry(&mut pack, "champions/../../evil.png", PNG);
    entry(&mut pack, "champions\\..\\evil.png", PNG);
    entry(&mut pack, "secrets/tft_ahri.png", PNG); // unknown folder → skipped
    entry(&mut pack, "traits/not_png.png", b"text"); // not a PNG → skipped
    entry(&mut pack, "augments/aug_a.png", PNG); // wanted, written
    pack.extend_from_slice(&[9, 0, b'x']); // truncated tail → ignored, no panic

    let wanted = vec![
        (IconKind::Champion, "tft_ahri".to_string()),
        (IconKind::Item, "sword".to_string()),
        (IconKind::Trait, "not_png".to_string()),
        (IconKind::Augment, "aug_a".to_string()),
    ];
    assert_eq!(seed_from_pack(&pack, &wanted), 2);
    assert_eq!(std::fs::read(icon_path(IconKind::Champion, "tft_ahri")).unwrap(), PNG);
    assert_eq!(std::fs::read(icon_path(IconKind::Augment, "aug_a")).unwrap(), PNG);
    assert_eq!(std::fs::read(&cached).unwrap(), b"cached-sword");
    assert!(!icon_path(IconKind::Champion, "tft_old").exists());
    assert!(!icon_path(IconKind::Trait, "not_png").exists());
    assert!(!root.join("evil.png").exists() && !root.join("cache").join("evil.png").exists());

    // Second run: everything wanted is cached → nothing written. Bad magic → nothing.
    assert_eq!(seed_from_pack(&pack, &wanted), 0);
    assert_eq!(seed_from_pack(b"NOTAPACK", &wanted), 0);

    let _ = std::fs::remove_dir_all(&root);
}
