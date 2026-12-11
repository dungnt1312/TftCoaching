//! Coaching: profile fields it relies on (last round, LP history), the report numbers and the rule
//! tips (the AI chat side is covered by `llm_chat_requests`).

use serde_json::json;
use tft_core::meta_snapshot::{CompStats, ItemInfo, ItemKind, MetaComp, MetaSnapshot, UnitInfo};
use tft_core::player_coaching_analysis::{analyze, match_meta_comp};
use tft_core::player_coaching_tips::{TipTone, coaching_tips};
use tft_core::player_profile::{MatchUnit, PlayerMatch, PlayerProfile, parse_profile};

fn item(name: &str, kind: ItemKind) -> ItemInfo {
    ItemInfo { name: name.into(), kind, ..Default::default() }
}

/// Two meta comps (A: a1..a4, B: b1..b4), one component and four completed items; `a1` usually
/// holds IE / Edge / Bloodthirster.
fn snapshot() -> MetaSnapshot {
    let comp = |id: &str, title: &str, units: [&str; 4], avg: f64| MetaComp {
        id: id.into(),
        title: title.into(),
        units: units.iter().map(|u| u.to_string()).collect(),
        stats: CompStats { games: 1000., avg_place: avg, top4: 0.5, win: 0.1 },
        ..Default::default()
    };
    let mut s = MetaSnapshot { set_name: "TFTSet19".into(), patch: "19.1c".into(), ..Default::default() };
    s.comps = vec![comp("A", "Đội A", ["a1", "a2", "a3", "a4"], 4.0), comp("B", "Đội B", ["b1", "b2", "b3", "b4"], 4.3)];
    for (id, kind) in [("sword", ItemKind::Component), ("ie", ItemKind::Completed), ("edge", ItemKind::Completed), ("bt", ItemKind::Completed), ("warmog", ItemKind::Completed)] {
        s.items.insert(id.into(), item(&id.to_uppercase(), kind));
    }
    s.units.insert("a1".into(), UnitInfo { name: "Tướng A1".into(), cost: 4, best_items: vec!["ie".into(), "edge".into(), "bt".into()], ..Default::default() });
    s
}

fn unit(id: &str, stars: u8, items: &[&str]) -> MatchUnit {
    MatchUnit { id: id.into(), stars, items: items.iter().map(|s| s.to_string()).collect() }
}

fn game(placement: u8, level: u8, units: Vec<MatchUnit>) -> PlayerMatch {
    PlayerMatch { placement, timestamp_ms: 0, queue_id: 1100, patch: "19.1".into(), duration_s: 0, level, lobby_rating: String::new(), units, traits: vec![], last_round: 30, ..Default::default() }
}

fn comp_a(items: &[&str]) -> Vec<MatchUnit> {
    vec![unit("a1", 2, items), unit("a2", 2, &[]), unit("a3", 1, &[]), unit("x", 1, &[])]
}

fn profile() -> PlayerProfile {
    PlayerProfile {
        matches: vec![
            game(2, 4, comp_a(&["ie", "edge", "bt"])),
            game(3, 4, comp_a(&["ie", "edge", "warmog"])),
            game(6, 7, comp_a(&["warmog", "warmog", "warmog", "sword"])),
            game(7, 6, vec![unit("z1", 1, &["sword"]), unit("z2", 1, &[])]),
            game(8, 7, vec![unit("b1", 1, &[]), unit("b2", 1, &[]), unit("b3", 1, &[])]),
        ],
        ..Default::default()
    }
}

#[test]
fn profile_keeps_last_round_and_current_set_lp_history() {
    let raw = json!({
        "summoner": {"riot_id": "Me#VN2"},
        "matches": [{"placement": 3, "tft_set": "TFTSet19", "summary": {"level": 8, "last_round": 31}}],
        "ranked_rating_changes": [
            {"num_games": 10, "rating_text": "GOLD II 71 LP", "rating_numeric": 1471, "tft_set_name": "TFTSet19", "queue_id": 1100},
            {"num_games": 8, "rating_text": "GOLD IV 96 LP", "rating_numeric": 1296, "tft_set_name": "TFTSet19", "queue_id": 1100},
            {"num_games": 50, "rating_text": "MASTER I", "rating_numeric": 3100, "tft_set_name": "TFTSet18", "queue_id": 1100},
            {"num_games": 3, "rating_text": "BLUE", "rating_numeric": 2000, "tft_set_name": "TFTSet19", "queue_id": 1130}
        ]
    });
    let p = parse_profile(&raw.to_string(), "vn2", "Me#VN2").unwrap();
    assert_eq!(p.matches[0].last_round, 31);
    let lp: Vec<i32> = p.lp_history.iter().map(|l| l.rating_numeric).collect();
    assert_eq!(lp, vec![1296, 1471], "only ranked queue of the matches' set, oldest first");
}

#[test]
fn boards_are_matched_to_meta_comps_by_unit_overlap() {
    let s = snapshot();
    assert_eq!(match_meta_comp(&s, &profile().matches[0]), Some(0), "3/4 units of comp A");
    assert_eq!(match_meta_comp(&s, &profile().matches[3]), None, "no overlap");
    assert_eq!(match_meta_comp(&s, &profile().matches[4]), Some(1), "3/4 units of comp B");
}

#[test]
fn report_counts_comps_levels_boards_and_items() {
    let r = analyze(&profile(), &snapshot());
    assert_eq!(r.summary.games, 5);
    assert_eq!(r.placements, [0, 1, 1, 0, 0, 1, 1, 1]);
    assert_eq!(r.comps[0].comp_id.as_deref(), Some("A"));
    assert_eq!(r.comps[0].games, 3);
    assert!((r.comps[0].avg_place - 11. / 3.).abs() < 1e-9);
    assert_eq!(r.comps[0].meta_avg_place, Some(4.0));
    assert!(r.comps.iter().any(|c| c.comp_id.is_none() && c.games == 1));
    assert_eq!(r.level.bot4_at_7_or_lower, 3);
    assert!((r.level.avg_top4 - 4.).abs() < 1e-9);
    // Boards with fewer units than the level: the level-7/6/7 games.
    assert_eq!(r.board.games_with_empty_slots, 3);
    assert_eq!(r.items.games_with_loose_components, 2);
    // a1 held 3 completed items in 3 games: IE/Edge/BT and IE/Edge/Warmog follow the meta.
    assert_eq!(r.items.carry_builds, 3);
    assert_eq!(r.items.carry_builds_meta, 2);
    assert_eq!(r.items.off_meta_examples.len(), 1);
}

#[test]
fn tips_flag_the_costly_habits_first() {
    let s = snapshot();
    let tips = coaching_tips(&analyze(&profile(), &s), &s);
    let titles: Vec<&str> = tips.iter().map(|t| t.title.as_str()).collect();
    for expected in ["Bị loại khi còn cấp thấp", "Bàn cờ thiếu tướng", "Còn mảnh đồ chưa ghép", "Mẫu còn nhỏ"] {
        assert!(titles.contains(&expected), "missing tip {expected}: {titles:?}");
    }
    assert!(tips.windows(2).all(|w| w[0].tone <= w[1].tone), "warnings first");
    assert_eq!(tips[0].tone, TipTone::Warning);
}

#[test]
fn report_is_deterministic_so_ai_cache_keys_are_stable() {
    // Two comps played once each with the same placement: ties must always sort the same way.
    let p = PlayerProfile {
        matches: vec![game(4, 8, comp_a(&[])), game(4, 8, vec![unit("b1", 1, &[]), unit("b2", 1, &[]), unit("b3", 1, &[])])],
        ..Default::default()
    };
    let s = snapshot();
    let first = serde_json::to_string(&analyze(&p, &s)).unwrap();
    for _ in 0..20 {
        assert_eq!(serde_json::to_string(&analyze(&p, &s)).unwrap(), first);
    }
    let ids: Vec<_> = analyze(&p, &s).comps.iter().map(|c| c.comp_id.clone()).collect();
    assert_eq!(ids, vec![Some("A".to_string()), Some("B".to_string())]);
}

#[test]
fn other_modes_and_unknown_placements_are_left_out() {
    let mut hyper_roll = game(1, 9, comp_a(&[]));
    hyper_roll.queue_id = 1130;
    let p = PlayerProfile { matches: vec![game(0, 8, comp_a(&[])), hyper_roll, game(3, 8, comp_a(&[]))], ..Default::default() };
    let r = analyze(&p, &snapshot());
    assert_eq!(r.summary.games, 1);
    assert_eq!(r.placements.iter().sum::<u32>(), 1);
    assert!((r.comps[0].avg_place - 3.).abs() < 1e-9);
}

#[test]
fn lp_trend_covers_only_the_analysed_ranked_games() {
    let lp = |games: u32, rating: i32| tft_core::player_profile::LpPoint { games, rating_text: String::new(), rating_numeric: rating, timestamp_ms: 0 };
    // 5 ranked games analysed; the set history goes back 150 games.
    let p = PlayerProfile { lp_history: vec![lp(1, 1000), lp(150, 1500), lp(152, 1550), lp(155, 1600)], ..profile() };
    let r = analyze(&p, &snapshot());
    assert_eq!(r.lp_first.as_ref().map(|l| l.games), Some(150));
    assert_eq!(r.lp_last.as_ref().map(|l| l.games), Some(155));
}

#[test]
fn thiefs_gloves_holder_is_not_judged_as_a_build() {
    let p = PlayerProfile { matches: vec![game(4, 8, comp_a(&["DA_ThiefsGloves", "warmog", "warmog", "warmog"]))], ..Default::default() };
    assert_eq!(analyze(&p, &snapshot()).items.carry_builds, 0);
}

#[test]
fn empty_history_gives_one_friendly_tip() {
    let s = snapshot();
    let tips = coaching_tips(&analyze(&PlayerProfile::default(), &s), &s);
    assert_eq!(tips.len(), 1);
}

/// Manual check on the owner's real data: `cargo test -p tft-core --test player_coaching_analysis
/// -- --ignored --nocapture` (uses the app's cached meta + last searched player; at most one
/// profile request when that cache expired).
#[test]
#[ignore = "uses the local app cache and may hit the live MetaTFT API"]
fn live_coaching_on_cached_data() {
    // An older cache format is rebuilt from the HTTP cache (network only for expired entries).
    let snap = tft_core::meta_cache_store::load_cached()
        .unwrap_or_else(|| tft_core::metatft_client::fetch_snapshot(Default::default(), false).expect("meta"));
    let (region, riot_id) = tft_core::player_profile::load_last_search().expect("search a player in the app first");
    let profile = tft_core::player_profile::fetch_profile(&region, &riot_id, &snap.set_name, false).unwrap();
    let report = analyze(&profile, &snap);
    println!("{}", serde_json::to_string_pretty(&report).unwrap());
    for t in coaching_tips(&report, &snap) {
        println!("[{:?}] {} — {}", t.tone, t.title, t.detail);
    }
}
