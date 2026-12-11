//! New season → old season's icons and cached responses are deleted; stale cache entries are
//! pruned. Runs against an isolated cache dir.

use tft_core::http_json_cache::prune_older_than;
use tft_core::season_cache::on_set_seen;

#[test]
fn season_switch_and_prune() {
    let dir = std::env::temp_dir().join(format!("tft-season-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // SAFETY: set once, before any other thread of this test binary reads the variable.
    unsafe { std::env::set_var("TFT_CACHE_DIR", &dir) };
    let icon = dir.join("icons/champions/da_a.png");
    std::fs::create_dir_all(icon.parent().unwrap()).unwrap();
    std::fs::write(&icon, b"png").unwrap();

    // First sighting only records the set; same set again changes nothing.
    assert!(!on_set_seen("TFTSet19"));
    assert!(!on_set_seen("TFTSet19"));
    assert!(icon.exists());

    // Stale http entries are pruned, fresh ones kept.
    let http = dir.join("http");
    std::fs::create_dir_all(&http).unwrap();
    let now = tft_core::metatft_client::now_ms();
    for (hash, age_days) in [("old", 30u64), ("new", 1)] {
        let meta = serde_json::json!({"url": format!("https://x/{hash}"), "fetched_at_ms": now - age_days * 86_400_000, "etag": null, "last_modified": null});
        std::fs::write(http.join(format!("{hash}.meta.json")), meta.to_string()).unwrap();
        std::fs::write(http.join(format!("{hash}.body")), b"{}").unwrap();
    }
    assert_eq!(prune_older_than(14 * 86_400_000), 1);
    assert!(!http.join("old.body").exists() && http.join("new.body").exists());

    // A new season wipes the old season's icons and responses.
    assert!(on_set_seen("TFTSet20"));
    assert!(!icon.exists());
    assert!(!http.exists());
    assert_eq!(std::fs::read_to_string(dir.join("current_set.txt")).unwrap(), "TFTSet20");
    let _ = std::fs::remove_dir_all(&dir);
}
