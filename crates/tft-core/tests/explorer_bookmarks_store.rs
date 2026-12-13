//! Explorer bookmarks + recent filter sets: naming, caps, recent-list merging, tolerant loading.

use std::path::PathBuf;
use tft_core::explorer_bookmarks_store::{ExplorerBookmarks, MAX_BOOKMARKS, MAX_RECENT};
use tft_core::metatft_explorer_query::{ExplorerQuery, UnitCond};

fn scratch_file(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tftc-explorer-bookmarks-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir.join("explorer-bookmarks.json")
}

fn query(unit: &str) -> ExplorerQuery {
    let mut q = ExplorerQuery::default();
    q.set_unit(unit, 2);
    q
}

#[test]
fn round_trip_keeps_every_condition_field() {
    let file = scratch_file("roundtrip");
    assert_eq!(ExplorerBookmarks::load_from(&file), ExplorerBookmarks::default(), "no file yet");
    let mut q = query("DA_Jhin19");
    q.put_unit(UnitCond { exact_star: true, items: Some(0), excluded: true, ..UnitCond::new("DA_Thresh19", 3) });
    q.set_item_copies("DA_Deathblade", Some("DA_Jhin19"), 2);
    q.set_trait("DA_Virtuosos19", 2, 3);
    q.level = Some(9);
    let mut store = ExplorerBookmarks::default();
    store.add("  Jhin cấp 9  ", &q).unwrap();
    assert!(store.record_recent(&q));
    store.save_to(&file).unwrap();
    let back = ExplorerBookmarks::load_from(&file);
    assert_eq!(back, store);
    assert_eq!(back.bookmarks[0].name, "Jhin cấp 9");
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}

#[test]
fn bookmarks_overwrite_by_name_and_refuse_past_the_cap() {
    let mut store = ExplorerBookmarks::default();
    assert!(store.add(" ", &query("A")).is_err(), "a name is required");
    assert!(store.add("x", &ExplorerQuery::default()).is_err(), "nothing to save");
    for i in 0..MAX_BOOKMARKS {
        store.add(&format!("b{i}"), &query("A")).unwrap();
    }
    assert!(store.add("one more", &query("A")).is_err());
    store.add("b0", &query("B")).unwrap();
    assert_eq!((store.bookmarks.len(), store.bookmarks[0].name.as_str()), (MAX_BOOKMARKS, "b0"));
    assert_eq!(store.bookmarks[0].query, query("B"));
    store.remove("b0");
    assert!(store.bookmarks.iter().all(|b| b.name != "b0"));
}

#[test]
fn recent_merges_build_up_steps_dedupes_and_caps() {
    let mut store = ExplorerBookmarks::default();
    assert!(!store.record_recent(&ExplorerQuery::default()));
    let mut q = query("A");
    assert!(store.record_recent(&q));
    assert!(!store.record_recent(&q), "a refetch changes nothing");
    q.level = Some(8);
    store.record_recent(&q);
    assert_eq!(store.recent, [q.clone()], "A then A + level 8 is one line");
    // Removing a condition is a new filter set; going back moves the old one up.
    store.record_recent(&query("A"));
    assert_eq!(store.recent, [query("A"), q.clone()]);
    store.record_recent(&q);
    assert_eq!(store.recent, [q]);
    for i in 0..MAX_RECENT + 3 {
        store.record_recent(&query(&format!("U{i}")));
    }
    assert_eq!(store.recent.len(), MAX_RECENT);
    assert_eq!(store.recent[0], query(&format!("U{}", MAX_RECENT + 2)));
}

#[test]
fn bad_entries_are_dropped_one_by_one() {
    let file = scratch_file("tolerant");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(
        &file,
        r#"{"future_key": 1,
            "bookmarks": [
              {"name": "ok", "query": {"units": [{"id": "DA_Jhin19", "min_star": 9}], "unknown": true}},
              {"name": "ok", "query": {"level": 8}},
              {"name": "bad id", "query": {"units": [{"id": "x&rank=ALL", "min_star": 1}]}},
              {"name": "empty", "query": {}},
              {"oops": 1}, 5],
            "recent": [{"level": 99}, {"level": 9}, {"level": 9}, "text"]}"#,
    )
    .unwrap();
    let store = ExplorerBookmarks::load_from(&file);
    assert_eq!(store.bookmarks.len(), 1);
    assert_eq!(store.bookmarks[0].query.units, [UnitCond::new("DA_Jhin19", 3)]);
    assert_eq!(store.recent.len(), 1);
    // Wrong shapes are just empty; a non-JSON file is set aside, not overwritten.
    std::fs::write(&file, r#"{"bookmarks": 3}"#).unwrap();
    assert_eq!(ExplorerBookmarks::load_from(&file), ExplorerBookmarks::default());
    std::fs::write(&file, "{ half a fi").unwrap();
    assert_eq!(ExplorerBookmarks::load_from(&file), ExplorerBookmarks::default());
    assert!(!file.exists() && file.with_extension("json.bad").exists());
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}
