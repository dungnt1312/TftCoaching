//! Release icon bundle → cache seeding: copies only wanted icons the cache lacks.

use tft_core::icon_cache::{IconKind, icon_path};
use tft_core::icon_seed_bundle::seed_from;

#[test]
fn copies_only_wanted_missing_icons() {
    let root = std::env::temp_dir().join(format!("tft-seed-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let cache = root.join("cache");
    let bundle = root.join("bundle");
    // SAFETY: this test binary has a single test, so no other thread reads the env meanwhile.
    unsafe { std::env::set_var("TFT_CACHE_DIR", &cache) };

    std::fs::create_dir_all(bundle.join("champions")).unwrap();
    std::fs::create_dir_all(bundle.join("items")).unwrap();
    std::fs::write(bundle.join("champions/tft_ahri.png"), b"bundled-ahri").unwrap();
    std::fs::write(bundle.join("champions/tft_old.png"), b"unused").unwrap();
    std::fs::write(bundle.join("items/sword.png"), b"bundled-sword").unwrap();
    // Already in the cache: must not be overwritten.
    let cached_sword = icon_path(IconKind::Item, "sword");
    std::fs::create_dir_all(cached_sword.parent().unwrap()).unwrap();
    std::fs::write(&cached_sword, b"cached-sword").unwrap();

    let wanted = vec![
        (IconKind::Champion, "tft_ahri".to_string()),
        (IconKind::Item, "sword".to_string()),
        (IconKind::Trait, "not_in_bundle".to_string()),
    ];
    assert_eq!(seed_from(&bundle, &wanted), 1);
    assert_eq!(std::fs::read(icon_path(IconKind::Champion, "tft_ahri")).unwrap(), b"bundled-ahri");
    assert_eq!(std::fs::read(&cached_sword).unwrap(), b"cached-sword");
    assert!(!icon_path(IconKind::Champion, "tft_old").exists());
    assert!(!icon_path(IconKind::Trait, "not_in_bundle").exists());

    let _ = std::fs::remove_dir_all(&root);
}
