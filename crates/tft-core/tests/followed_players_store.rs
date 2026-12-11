//! Follow list: toggling (case-insensitive identity, cap, validation), persistence round-trip
//! through `TFT_CACHE_DIR` (the only test here touching it) and the per-player summary.

use tft_core::followed_players_store::{FollowedPlayer, MAX_FOLLOWED, load_followed, save_followed, summarize_followed, toggle_followed};
use tft_core::player_profile::{PlayerMatch, PlayerProfile};

#[test]
fn toggle_follows_then_unfollows_case_insensitively() {
    let mut list = Vec::new();
    assert!(toggle_followed(&mut list, "vn2", "Tên Hay#VN2").unwrap());
    assert_eq!(list, vec![FollowedPlayer { region: "VN2".into(), riot_id: "Tên Hay#VN2".into() }]);
    assert!(!toggle_followed(&mut list, "VN2", "tên hay#vn2").unwrap());
    assert!(list.is_empty());
}

#[test]
fn same_name_on_other_region_is_a_different_player() {
    let mut list = Vec::new();
    toggle_followed(&mut list, "VN2", "A#1").unwrap();
    assert!(toggle_followed(&mut list, "KR", "A#1").unwrap());
    assert_eq!(list.len(), 2);
}

#[test]
fn rejects_invalid_ids_and_caps_the_list() {
    let mut list = Vec::new();
    assert!(toggle_followed(&mut list, "VN2", "no-tag").is_err());
    assert!(toggle_followed(&mut list, "", "A#1").is_err());
    for i in 0..MAX_FOLLOWED {
        toggle_followed(&mut list, "VN2", &format!("P{i}#1")).unwrap();
    }
    assert!(toggle_followed(&mut list, "VN2", "Extra#1").is_err());
    assert_eq!(list.len(), MAX_FOLLOWED);
    // Unfollowing still works at the cap.
    assert!(!toggle_followed(&mut list, "VN2", "P0#1").unwrap());
}

#[test]
fn save_load_round_trip_drops_bad_and_duplicate_entries() {
    let dir = std::env::temp_dir().join(format!("tft-follow-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    unsafe { std::env::set_var("TFT_CACHE_DIR", &dir) };
    assert!(load_followed().is_empty());
    let list = vec![FollowedPlayer::new("vn2", "A#1"), FollowedPlayer::new("KR", "B#2")];
    save_followed(&list).unwrap();
    assert_eq!(load_followed(), list);
    std::fs::write(
        dir.join("followed-players.json"),
        r#"[{"region":"VN2","riot_id":"A#1"},{"region":"vn2","riot_id":"a #1"},{"region":"VN2","riot_id":"bad"},{"oops":1},{"region":"KR","riot_id":"B#2"}]"#,
    )
    .unwrap();
    assert_eq!(load_followed(), vec![FollowedPlayer::new("VN2", "A#1"), FollowedPlayer::new("KR", "B#2")]);
    std::fs::write(dir.join("followed-players.json"), "not json").unwrap();
    assert!(load_followed().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn summary_takes_newest_matches_and_last_known_lp() {
    let m = |placement: u8, ts: u64, lp: Option<i32>| PlayerMatch { placement, timestamp_ms: ts, lp_delta: lp, ..Default::default() };
    let profile = PlayerProfile {
        riot_id: "A#1".into(),
        rank_text: "GOLD II 71 LP".into(),
        matches: (0..10).map(|i| m(i as u8 % 8 + 1, 1000 - i, if i == 1 { Some(-20) } else { None })).collect(),
        ..Default::default()
    };
    let s = summarize_followed(&profile);
    assert_eq!(s.recent_placements, vec![1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(s.last_match_ms, Some(1000));
    assert_eq!(s.last_lp_delta, Some(-20));
    assert_eq!(summarize_followed(&PlayerProfile::default()).last_match_ms, None);
}
