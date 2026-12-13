//! Lobby parsing of a real MetaTFT match JSON (fixture) and the per-match analysis notes.

use tft_core::match_analysis::{NoteTone, analyze_match, board_value};
use tft_core::match_detail::{MatchDetail, parse_match_detail};
use tft_core::meta_snapshot::{CompStats, MetaComp, MetaSnapshot, UnitInfo};
use tft_core::player_profile::MatchUnit;

fn fixture() -> MatchDetail {
    let path = format!("{}/tests/fixtures/match_detail_lobby.json", env!("CARGO_MANIFEST_DIR"));
    parse_match_detail(&std::fs::read_to_string(path).expect("fixture")).expect("parse")
}

#[test]
fn parses_lobby_sorted_by_placement() {
    let d = fixture();
    assert_eq!(d.match_id, "VN2_1667224643");
    assert_eq!((d.queue_id, d.patch.as_str()), (1100, "19.1"));
    assert_eq!(d.players.len(), 8);
    assert_eq!(d.players.iter().map(|p| p.placement).collect::<Vec<_>>(), vec![1, 2, 3, 4, 5, 6, 7, 8]);
    let me = d.player_index("", "testplayerone#tp1").expect("player in lobby");
    let p = &d.players[me];
    assert_eq!((p.placement, p.level, p.last_round, p.gold_left), (1, 7, 34, 31));
    assert_eq!(p.rank_text, "GOLD III 84 LP");
    assert_eq!(p.units.len(), 7);
    assert_eq!((p.units[0].id.as_str(), p.units[0].stars, p.units[0].items.len()), ("DA_Qiyana19", 3, 3));
    // Traits: active only, strongest style first.
    assert!(p.traits.iter().all(|t| t.tier_current > 0));
    assert!(p.traits.windows(2).all(|w| w[0].style >= w[1].style));
    assert_eq!(d.player_index("", "nobody#x"), None);
}

#[test]
fn rejects_empty_or_foreign_data() {
    assert!(parse_match_detail("{}").is_err());
    assert!(tft_core::match_detail::fetch_match_detail("https://evil.example.com/x.json", false).is_err());
    assert!(tft_core::match_detail::fetch_match_detail("http://matches3.metatft.com/x.json", false).is_err());
}

fn unit(id: &str, stars: u8, items: &[&str]) -> MatchUnit {
    MatchUnit { id: id.into(), stars, items: items.iter().map(|s| s.to_string()).collect() }
}

/// Meta comp "Q" = the fixture winner's core (Qiyana, Gragas, Evelynn, K'Sante) plus one unit the
/// winner did not play; Qiyana usually holds IE / Edge / Hand of Justice.
fn snapshot() -> MetaSnapshot {
    let mut s = MetaSnapshot::default();
    s.comps = vec![MetaComp {
        id: "Q".into(),
        title: "Qiyana Sát Thủ".into(),
        units: ["DA_Qiyana19", "DA_Gragas19", "DA_Evelynn19", "DA_KSante19", "DA_Jinx19"].iter().map(|u| u.to_string()).collect(),
        stats: CompStats { games: 500., avg_place: 3.9, top4: 0.55, win: 0.15 },
        ..Default::default()
    }];
    for (id, cost) in [("DA_Qiyana19", 4), ("DA_Gragas19", 1), ("DA_Evelynn19", 2), ("DA_KSante19", 1), ("DA_Jinx19", 5), ("DA_Kennen19", 2)] {
        s.units.insert(id.into(), UnitInfo { name: id.trim_start_matches("DA_").into(), cost, ..Default::default() });
    }
    s.units.get_mut("DA_Qiyana19").unwrap().best_items = vec!["DA_InfinityEdge".into(), "DA_EdgeOfNight".into(), "DA_HandOfJustice".into()];
    s
}

#[test]
fn board_value_weights_cost_and_stars() {
    let s = snapshot();
    // 4-cost 3★ = 36, 1-cost 2★ = 3, unknown unit counts as 1-cost 1★ = 1.
    assert_eq!(board_value(&[unit("DA_Qiyana19", 3, &[]), unit("DA_Gragas19", 2, &[]), unit("X", 1, &[])], &s), 40);
}

#[test]
fn analysis_of_the_winner() {
    let d = fixture();
    let s = snapshot();
    let me = d.player_index("", "TestPlayerOne#TP1").unwrap();
    let a = analyze_match(&d, me, &s);
    assert_eq!(a.rows.len(), 8);
    assert_eq!(a.my_row().comp, Some(0));
    assert_eq!(a.missing_units, vec!["DA_Jinx19".to_string()]);
    // Qiyana holds exactly her popular items.
    let qiyana = a.carries.iter().find(|c| c.unit == "DA_Qiyana19").unwrap();
    assert_eq!(qiyana.shared, 3);
    assert!(a.rows.iter().all(|r| (1..=8).contains(&r.board_rank)));
    let texts: Vec<&str> = a.notes.iter().map(|n| n.text.as_str()).collect();
    assert!(texts.iter().any(|t| t.starts_with("Nhất phòng")), "{texts:?}");
    // Level 7 vs lobby average 8.5 → warning; a winner gets no "winner played" line.
    assert!(a.notes.iter().any(|n| n.tone == NoteTone::Warn && n.text.contains("Cấp 7")), "{texts:?}");
    assert!(!texts.iter().any(|t| t.starts_with("Người nhất")));
    assert!(!texts.iter().any(|t| t.contains("vàng")), "winner is never told about gold left");
}

#[test]
fn analysis_of_a_bottom_four_player() {
    let d = fixture();
    let s = snapshot();
    let last = d.players.len() - 1;
    let a = analyze_match(&d, last, &s);
    let texts: Vec<&str> = a.notes.iter().map(|n| n.text.as_str()).collect();
    // 8th, eliminated at round 26 (stage 5) with 53 gold banked.
    assert!(texts.iter().any(|t| t.contains("Hạng 8") && t.contains("5-")), "{texts:?}");
    assert!(texts.iter().any(|t| t.contains("53 vàng")), "{texts:?}");
    assert!(texts.iter().any(|t| t.starts_with("Người nhất chơi Qiyana Sát Thủ")), "{texts:?}");
}

#[test]
fn finds_player_by_puuid_after_rename_and_reads_platform() {
    let d = fixture();
    let puuid = d.players[0].puuid.clone();
    assert!(!puuid.is_empty());
    // Old name in the lobby, new name on the profile: the puuid still finds them.
    assert_eq!(d.player_index(&puuid, "Renamed#NEW"), Some(0));
    assert_eq!(d.platform(), "VN2");
}
