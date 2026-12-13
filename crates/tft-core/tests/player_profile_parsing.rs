//! Player profile parsing against a trimmed real MetaTFT response, summary math, Riot ID
//! validation and URL encoding. One `#[ignore]` test hits the live API.

use tft_core::player_profile::{PlayerMatch, parse_profile, profile_url, split_riot_id, summarize};

fn fixture_profile() -> tft_core::player_profile::PlayerProfile {
    let path = format!("{}/tests/fixtures/player_profile.json", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(path).expect("fixture");
    parse_profile(&text, "vn2", "test player nine#TP9").expect("parse")
}

fn m(placement: u8) -> PlayerMatch {
    PlayerMatch {
        placement,
        timestamp_ms: 0,
        queue_id: 1100,
        patch: String::new(),
        duration_s: 0,
        level: 8,
        lobby_rating: String::new(),
        units: vec![],
        traits: vec![],
        last_round: 0,
        ..Default::default()
    }
}

#[test]
fn parses_fixture_fields() {
    let p = fixture_profile();
    assert_eq!(p.riot_id, "test player nine#TP9");
    assert_eq!(p.region, "VN2");
    assert_eq!(p.level, 115);
    assert_eq!(p.rank_text, "MASTER I 0 LP");
    assert_eq!(p.peak_text, "CHALLENGER I 1899 LP");
    assert_eq!(p.ranked_games, 647);
    assert_eq!(p.matches.len(), 5);

    let first = &p.matches[0];
    assert_eq!((first.placement, first.queue_id, first.level, first.duration_s), (7, 1090, 9, 1962));
    assert_eq!(first.timestamp_ms, 1785594630844);
    assert_eq!(first.patch, "16.15");
    assert_eq!(first.lobby_rating, "GRANDMASTER I 632 LP");
    assert_eq!(first.units.len(), 9);
    assert_eq!(first.units[4].id, "TFT17_Nami");
    assert_eq!(first.units[4].stars, 2);
    assert_eq!(first.units[4].items.len(), 3);
    assert!(first.traits.contains(&("TFT17_SpaceGroove".to_string(), 3)));
}

#[test]
fn null_fields_become_defaults() {
    let p = fixture_profile();
    assert_eq!(p.matches[4].lobby_rating, "");
    assert_eq!(p.matches[4].patch, "");
}

#[test]
fn unknown_player_error_json_is_not_found() {
    let err = parse_profile(r#"{"detail":"not found"}"#, "VN2", "a#b").unwrap_err();
    assert!(err.to_string().contains("Không tìm thấy người chơi"));
}

#[test]
fn summarize_math_uses_last_20() {
    let mut matches: Vec<PlayerMatch> = [1, 2, 5, 8].iter().map(|&p| m(p)).collect();
    let s = summarize(&matches);
    assert_eq!(s.games, 4);
    assert!((s.avg_place - 4.0).abs() < 1e-9);
    assert!((s.top4_rate - 50.0).abs() < 1e-9);
    assert!((s.win_rate - 25.0).abs() < 1e-9);

    // 20 firsts followed by 10 eighths: only the first 20 count.
    matches = (0..20).map(|_| m(1)).chain((0..10).map(|_| m(8))).collect();
    let s = summarize(&matches);
    assert_eq!(s.games, 20);
    assert!((s.avg_place - 1.0).abs() < 1e-9);
    assert!((s.win_rate - 100.0).abs() < 1e-9);
    assert_eq!(summarize(&[]).games, 0);
}

#[test]
fn riot_id_validation() {
    assert_eq!(split_riot_id("  test player nine # TP9 ").unwrap(), ("test player nine".into(), "TP9".into()));
    for bad in ["", "NoTag", "#1234", "Name#", " # "] {
        let err = split_riot_id(bad).unwrap_err().to_string();
        assert!(err.contains("Tên#TAG"), "{bad:?} -> {err}");
    }
}

#[test]
fn url_percent_encodes_segments() {
    let url = profile_url("vn2", "Người Chơi/Một#VN2", "TFTSet17").unwrap();
    let s = url.as_str();
    assert!(s.starts_with("https://api.metatft.com/public/profile/lookup_by_riotid/VN2/"), "{s}");
    assert!(!s.contains(' '));
    assert!(s.contains("Ng%C6%B0%E1%BB%9Di%20Ch%C6%A1i%2FM%E1%BB%99t/VN2?"), "{s}");
    assert!(s.ends_with("source=full_profile&tft_set=TFTSet17"), "{s}");
}

#[test]
#[ignore = "hits the live MetaTFT API"]
fn live_player_lookup() {
    let p = tft_core::player_profile::fetch_profile("VN2", "test player nine#TP9", "TFTSet19", true).expect("live fetch");
    assert!(!p.matches.is_empty());
    assert!(p.level > 0);
    let missing = tft_core::player_profile::fetch_profile("VN2", "zzzz nobody qqqq#0000", "TFTSet19", true);
    assert!(missing.is_err());
}
