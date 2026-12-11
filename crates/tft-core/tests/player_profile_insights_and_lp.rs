//! Full-set profile fields (LP per match, server rank, season placements, earlier sets) against a
//! trimmed real MetaTFT response, plus the "Người chơi" page aggregates and queue filters.

use tft_core::player_profile::{MatchUnit, PlayerMatch, PlayerProfile, parse_profile, parse_profile_for_set};
use tft_core::player_profile_insights::{QueueFilter, filter_matches, insights};

fn full_profile() -> PlayerProfile {
    let path = format!("{}/tests/fixtures/player_profile_full_set.json", env!("CARGO_MANIFEST_DIR"));
    parse_profile(&std::fs::read_to_string(path).expect("fixture"), "vn2", "x#1").expect("parse")
}

#[test]
fn lp_delta_is_rating_after_minus_before() {
    let p = full_profile();
    let deltas: Vec<Option<i32>> = p.matches.iter().map(|m| m.lp_delta).collect();
    // Newest match's "after" is the current rank (3574); the others chain to the newer match.
    assert_eq!(deltas, vec![Some(35), Some(-13), Some(14), Some(-56), Some(47)]);
    assert_eq!(p.rank_numeric, 3574);
}

#[test]
fn parses_server_rank_placements_and_past_sets() {
    let p = full_profile();
    assert_eq!(p.server_rank, Some((1, 853_451)));
    assert_eq!(p.ranked_placements, [44, 34, 15, 11, 18, 16, 16, 11]);
    // Current set (19) excluded, newest first, "TFTSet9_2" is Set 9.5.
    let labels: Vec<&str> = p.past_seasons.iter().map(|s| s.set_label.as_str()).collect();
    assert_eq!(labels, vec!["18", "10", "9.5"]);
    assert_eq!(p.past_seasons[0].rating_text, "CHALLENGER I 1163 LP");
    assert_eq!(p.past_seasons[0].games, 681);
}

#[test]
fn old_fixture_without_new_fields_still_parses() {
    let path = format!("{}/tests/fixtures/player_profile.json", env!("CARGO_MANIFEST_DIR"));
    let p = parse_profile(&std::fs::read_to_string(path).unwrap(), "vn2", "x#1").unwrap();
    assert_eq!(p.server_rank, None);
    assert_eq!(p.ranked_placements, [0; 8]);
    assert!(p.past_seasons.is_empty());
}

#[test]
fn unknown_rating_breaks_the_lp_chain() {
    let json = r#"{"summoner":{"riot_id":"a#b"},"ranked":{"rating_numeric":1500,"rating_text":"GOLD I 0 LP"},"matches":[
        {"placement":1,"queue_id":1100,"summary":{"player_rating_numeric":1460}},
        {"placement":5,"queue_id":1090,"summary":{"player_rating_numeric":0}},
        {"placement":8,"queue_id":1100,"summary":{"player_rating_numeric":0}},
        {"placement":2,"queue_id":1100,"summary":{"player_rating_numeric":1400}},
        {"placement":3,"queue_id":1100,"summary":{"player_rating_numeric":1900}}]}"#;
    let p = parse_profile(json, "vn2", "a#b").unwrap();
    let deltas: Vec<Option<i32>> = p.matches.iter().map(|m| m.lp_delta).collect();
    // Normal game skipped; unknown rating → None and the next one has no "after"; a 500 LP jump is dropped.
    assert_eq!(deltas, vec![Some(40), None, None, None, None]);
}

fn game(placement: u8, queue_id: u32, units: &[(&str, &[&str])], traits: &[(&str, u8)], lp: Option<i32>) -> PlayerMatch {
    PlayerMatch {
        placement,
        queue_id,
        level: 8,
        units: units.iter().map(|(id, items)| MatchUnit { id: id.to_string(), stars: 2, items: items.iter().map(|s| s.to_string()).collect() }).collect(),
        traits: traits.iter().map(|(id, t)| (id.to_string(), *t)).collect(),
        lp_delta: lp,
        ..Default::default()
    }
}

#[test]
fn insights_aggregate_the_window() {
    let matches = vec![
        game(1, 1100, &[("Ahri", &["IE", "IE"]), ("Jinx", &["IE"])], &[("Mage", 3), ("Bruiser", 1)], Some(40)),
        game(6, 1100, &[("Ahri", &["Rabadon"])], &[("Mage", 2)], Some(-20)),
        game(3, 1090, &[("Jinx", &[])], &[], None),
    ];
    let all = insights(&filter_matches(&matches, QueueFilter::All, None), &no_breakpoints);
    assert_eq!(all.games, 3);
    assert_eq!(all.placements, [1, 0, 1, 0, 0, 1, 0, 0]);
    assert!((all.avg_place - 10. / 3.).abs() < 1e-9);
    assert!((all.top4_rate - 200. / 3.).abs() < 1e-9);
    assert_eq!(all.lp_change, Some(20));
    // Ahri and Jinx both played 2 games: the better average placement (Jinx 2.0) comes first.
    assert_eq!(all.champions.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), vec!["Jinx", "Ahri"]);
    // Item counted once per match even when doubled; bronze (tier 1) traits ignored.
    let ie = all.items.iter().find(|i| i.id == "IE").unwrap();
    assert_eq!((ie.games, ie.avg_place), (1, 1.));
    assert_eq!(all.traits.iter().map(|t| (t.id.as_str(), t.games)).collect::<Vec<_>>(), vec![("Mage", 2)]);

    let ranked = filter_matches(&matches, QueueFilter::Ranked, Some(1));
    assert_eq!(ranked.len(), 1);
    assert_eq!(ranked[0].placement, 1);
    let normal = insights(&filter_matches(&matches, QueueFilter::Normal, None), &no_breakpoints);
    assert_eq!((normal.games, normal.lp_change), (1, None));
    assert_eq!(insights(&[], &no_breakpoints).games, 0);
}

fn no_breakpoints(_: &str) -> Option<usize> {
    None
}

#[test]
fn single_breakpoint_traits_count_at_their_only_tier() {
    let matches = vec![game(2, 1100, &[], &[("Unique", 1), ("Mage", 1), ("Bruiser", 2)], None)];
    let bp = |id: &str| match id {
        "Unique" => Some(1),
        "Mage" => Some(4),
        _ => None,
    };
    let ins = insights(&filter_matches(&matches, QueueFilter::All, None), &bp);
    let mut ids: Vec<&str> = ins.traits.iter().map(|t| t.id.as_str()).collect();
    ids.sort();
    assert_eq!(ids, vec!["Bruiser", "Unique"]);
}

#[test]
fn stale_current_rank_gives_no_delta_for_newest_match() {
    // Rank read at 08:00 UTC, newest ranked match at 09:00 UTC → its "after" is unknown.
    let json = r#"{"summoner":{"riot_id":"a#b"},"ranked":{"rating_numeric":1500,"rating_text":"GOLD I 0 LP","timestamp":"2026-12-10T08:00:00.000"},"matches":[
        {"placement":1,"queue_id":1100,"match_timestamp":1796893200000,"summary":{"player_rating_numeric":1460}},
        {"placement":4,"queue_id":1100,"match_timestamp":1796880000000,"summary":{"player_rating_numeric":1440}}]}"#;
    let p = parse_profile(json, "vn2", "a#b").unwrap();
    assert_eq!(p.matches.iter().map(|m| m.lp_delta).collect::<Vec<_>>(), vec![None, Some(20)]);
    // Read after the match (09:30 UTC) → trusted.
    let fresh = json.replace("08:00:00", "09:30:00");
    let p = parse_profile(&fresh, "vn2", "a#b").unwrap();
    assert_eq!(p.matches[0].lp_delta, Some(40));
}

#[test]
fn requested_set_is_current_even_without_matches() {
    let json = r#"{"summoner":{"riot_id":"a#b"},"ranked":{"rating_text":"GOLD I 0 LP"},"matches":[],
        "rating_history":{"TFTSet19":{"1100":{"rating_text":"GOLD I 0 LP","num_games":3}},"TFTSet18":{"1100":{"rating_text":"MASTER I 5 LP","num_games":90}}},
        "ranked_rating_changes":[
            {"num_games":3,"rating_text":"GOLD I 0 LP","rating_numeric":1500,"tft_set_name":"TFTSet19","queue_id":1100},
            {"num_games":1,"rating_text":"GOLD IV 0 LP","rating_numeric":1200,"tft_set_name":"TFTSet19","queue_id":1100},
            {"num_games":90,"rating_text":"MASTER I 5 LP","rating_numeric":2805,"tft_set_name":"TFTSet18","queue_id":1100},
            {"num_games":2,"rating_text":"x","rating_numeric":1300,"tft_set_name":"TFTSet19","queue_id":1090}]}"#;
    let p = parse_profile_for_set(json, "vn2", "a#b", "TFTSet19").unwrap();
    assert_eq!(p.past_seasons.iter().map(|s| s.set_label.as_str()).collect::<Vec<_>>(), vec!["18"]);
    // Only ranked snapshots of the current set, oldest first.
    assert_eq!(p.lp_history.iter().map(|l| l.games).collect::<Vec<_>>(), vec![1, 3]);
}

fn afters(p: &PlayerProfile) -> Vec<Option<i32>> {
    p.matches.iter().map(|m| m.rating_after).collect()
}

#[test]
fn rating_after_chains_from_current_rank_and_skips_normal_games() {
    let json = r#"{"summoner":{"riot_id":"a#b"},"ranked":{"rating_numeric":1500,"rating_text":"GOLD I 0 LP"},"matches":[
        {"placement":1,"queue_id":1100,"summary":{"player_rating_numeric":1460}},
        {"placement":5,"queue_id":1090,"summary":{"player_rating_numeric":0}},
        {"placement":3,"queue_id":1100,"summary":{"player_rating_numeric":1430}}]}"#;
    let p = parse_profile(json, "vn2", "a#b").unwrap();
    assert_eq!(afters(&p), vec![Some(1500), None, Some(1460)]);
}

#[test]
fn rating_after_known_for_older_matches_when_newest_rank_is_stale() {
    let json = r#"{"summoner":{"riot_id":"a#b"},"ranked":{"rating_numeric":1500,"rating_text":"GOLD I 0 LP","timestamp":"2026-12-10T08:00:00.000"},"matches":[
        {"placement":1,"queue_id":1100,"match_timestamp":1796893200000,"summary":{"player_rating_numeric":1460}},
        {"placement":4,"queue_id":1100,"match_timestamp":1796880000000,"summary":{"player_rating_numeric":1440}}]}"#;
    let p = parse_profile(json, "vn2", "a#b").unwrap();
    assert_eq!(afters(&p), vec![None, Some(1460)]);
}

#[test]
fn rating_after_survives_a_filtered_delta_but_not_a_missing_rating() {
    // Middle match: 500 LP jump (delta dropped, chain continues). Last-but-one: unknown rating.
    let json = r#"{"summoner":{"riot_id":"a#b"},"ranked":{"rating_numeric":1500,"rating_text":"GOLD I 0 LP"},"matches":[
        {"placement":1,"queue_id":1100,"summary":{"player_rating_numeric":1460}},
        {"placement":2,"queue_id":1100,"summary":{"player_rating_numeric":900}},
        {"placement":3,"queue_id":1100,"summary":{"player_rating_numeric":0}},
        {"placement":4,"queue_id":1100,"summary":{"player_rating_numeric":800}}]}"#;
    let p = parse_profile(json, "vn2", "a#b").unwrap();
    assert_eq!(afters(&p), vec![Some(1500), Some(1460), Some(900), None]);
    assert_eq!(p.matches[1].lp_delta, None);
}
