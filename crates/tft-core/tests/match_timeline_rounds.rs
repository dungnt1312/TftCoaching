//! Round-by-round recordings: linking them to matches, parsing a real (anonymized, trimmed) file
//! and the summary / notes computed from the rounds.

use tft_core::match_analysis::NoteTone;
use tft_core::match_timeline::{MatchTimeline, RoundOutcome, Standing, TimelineRound, UnitDamage};
use tft_core::match_timeline_parsing::{fetch_match_timeline, parse_match_timeline};
use tft_core::match_timeline_summary::{standing_lines, summarize_timeline, timeline_notes};
use tft_core::player_profile::parse_profile;

/// Rounds 2-7 (monsters), 4-1, 4-2 and 5-2 (knocked out) of a game that ended 5th.
fn fixture(placement: u8) -> MatchTimeline {
    let path = format!("{}/tests/fixtures/match_timeline_rounds.json", env!("CARGO_MANIFEST_DIR"));
    parse_match_timeline(&std::fs::read_to_string(path).expect("fixture"), placement).expect("parse")
}

#[test]
fn parses_health_gold_rolls_and_result_of_each_round() {
    let t = fixture(5);
    assert_eq!(t.riot_id, "TestMe#ME1");
    assert_eq!(t.rounds.iter().map(|r| r.label.as_str()).collect::<Vec<_>>(), ["2-7", "4-1", "4-2", "5-2"]);
    let r = &t.rounds[1];
    assert_eq!((r.health_before, r.health, r.gold, r.level, r.rolls), (42, 31, Some(87), 7, 0));
    assert_eq!((r.pvp, r.outcome, r.stage(), r.health_lost()), (true, Some(RoundOutcome::Loss), 4, 11));
    // 13 shops seen = the free one + 12 rolls.
    assert_eq!(t.rounds[2].rolls, 12);
    assert_eq!(t.rounds[2].standings.len(), 8);
}

#[test]
fn boards_use_one_cell_numbering() {
    let t = fixture(5);
    let r = &t.rounds[2];
    // D1 = back row, first cell; A5 = front row, fifth cell.
    assert_eq!(r.board.first().map(|p| (p.cell, p.unit.id.as_str(), p.unit.items.len())), Some((1, "DA_Vayne19", 2)));
    assert_eq!(r.board.last().map(|p| p.cell), Some(26));
    // Opponent cells ("D_7") are numbered from their own back row.
    assert!(r.opponent_board.iter().any(|p| p.cell == 7 && p.unit.stars == 2 && p.unit.items.len() == 3));
    assert!(r.damage.windows(2).all(|w| w[0].total >= w[1].total) && !r.damage.is_empty());
    assert_eq!(r.shops.first().map(|s| s.len()), Some(5));
}

#[test]
fn monster_round_hides_the_previous_opponent() {
    let r = &fixture(5).rounds[0];
    assert!(!r.pvp && r.opponent.is_empty() && r.opponent_board.is_empty() && r.opponent_damage.is_empty());
    assert!(!r.board.is_empty());
}

#[test]
fn last_round_is_settled_by_the_final_place() {
    let lost = fixture(5);
    let last = lost.rounds.last().unwrap();
    assert_eq!((last.health_before, last.health, last.gold, last.outcome), (7, 0, None, Some(RoundOutcome::Loss)));
    let won = fixture(1);
    let last = won.rounds.last().unwrap();
    assert_eq!((last.health, last.outcome), (7, Some(RoundOutcome::Win)));
}

#[test]
fn broken_or_foreign_recordings_are_errors() {
    assert!(parse_match_timeline("{}", 1).is_err());
    assert!(parse_match_timeline(r#"{"stage_data":"[]"}"#, 1).is_err());
    assert!(parse_match_timeline(r#"{"stage_data":"not json"}"#, 1).is_err());
    assert!(fetch_match_timeline("https://evil.example.com/x.json", 1).is_err());
    // A round with every field missing still parses.
    let t = parse_match_timeline(r#"{"stage_data":"[{\"match_info\":{\"round_type\":{\"stage\":\"1-1\"}},\"me\":null}]"}"#, 0).unwrap();
    assert_eq!((t.rounds[0].health, t.rounds[0].gold, t.rounds[0].board.len()), (0, None, 0));
}

#[test]
fn recording_goes_to_the_match_the_player_left_at_that_time() {
    let matches = r#"[{"riot_match_id":"A","match_timestamp":10000000,"game_duration":2000,"summary":{"time_eliminated":1500}},
        {"riot_match_id":"B","match_timestamp":7000000,"game_duration":2000,"summary":{"time_eliminated":2000}}]"#;
    let link = |created: u64| {
        let json = format!(r#"{{"summoner":{{"riot_id":"A#1"}},"matches":{matches},"app_matches":[{{"match_data_url":"https://matches3.metatft.com/r.json","created_timestamp":{created}}}]}}"#);
        parse_profile(&json, "VN2", "A#1").unwrap().matches.iter().map(|m| !m.timeline_url.is_empty()).collect::<Vec<_>>()
    };
    // Out of A at 9 500 000 ms, out of B (won) at 7 000 000 ms; uploaded 20 s later.
    assert_eq!(link(9_520_000), [true, false]);
    assert_eq!(link(7_020_000), [false, true]);
    // Nothing close: a game missing from the list.
    assert_eq!(link(8_300_000), [false, false]);
}

#[test]
fn fields_of_an_unexpected_type_do_not_fail_the_match() {
    let stage = r#"[{"match_info":{"round_type":{"stage":"4-2","type":"PVP"},"opponent":"?"},"me":{"gold":"","health":"31","xp":{"level":""}},"shops":{},"rerolls":"3","item_bench":null}]"#;
    let json = serde_json::json!({ "stage_data": stage, "summoner_name": "A", "tagline": "1" }).to_string();
    let t = parse_match_timeline(&json, 0).unwrap();
    let r = &t.rounds[0];
    assert_eq!((r.gold, r.health, r.level, r.rolls, r.opponent.as_str(), r.shops.len()), (None, 31, 0, 2, "", 0));
}

/// A recording of these rounds: (label, type, health before, health after).
fn recording(rounds: &[(&str, &str, Option<u32>, Option<u32>)], placement: u8) -> MatchTimeline {
    let stages: Vec<serde_json::Value> = rounds
        .iter()
        .map(|(label, kind, before, after)| {
            serde_json::json!({
                "match_info": { "round_type": { "stage": label, "type": kind } },
                "me": { "health": after },
                "round_start_health": { "player_status": before.map(|h| serde_json::json!({ "A": { "health": h, "localplayer": true } })) },
            })
        })
        .collect();
    let json = serde_json::json!({ "stage_data": serde_json::to_string(&stages).unwrap(), "summoner_name": "A", "tagline": "1" });
    parse_match_timeline(&json.to_string(), placement).unwrap()
}

#[test]
fn a_missing_result_is_read_from_the_health() {
    use RoundOutcome::{Loss, Win};
    let t = recording(&[("3-1", "PVP", Some(80), Some(80)), ("3-2", "PVP", Some(80), Some(71)), ("3-3", "PVP", None, Some(71)), ("3-7", "PVE", Some(71), Some(71)), ("4-1", "PVP", Some(71), None)], 0);
    assert_eq!(t.rounds.iter().map(|r| r.outcome).collect::<Vec<_>>(), [Some(Win), Some(Loss), None, None, None]);
}

#[test]
fn unnamed_first_round_is_dropped_and_the_knockout_costs_health() {
    let t = recording(&[("unknown", "", None, Some(60)), ("5-5", "PVP", Some(20), Some(5)), ("5-6", "PVP", Some(0), Some(0))], 6);
    assert_eq!(t.rounds.iter().map(|r| r.label.as_str()).collect::<Vec<_>>(), ["5-5", "5-6"]);
    assert_eq!((t.rounds[1].health_before, t.rounds[1].health, t.rounds[1].health_lost()), (5, 0, 5));
}

#[test]
fn a_bad_recording_entry_does_not_break_the_profile() {
    let json = r#"{"summoner":{"riot_id":"A#1"},"matches":[{"riot_match_id":"A","match_timestamp":10000000,"game_duration":2000,"summary":{"time_eliminated":"1500"}}],
        "app_matches":[null,{"match_data_url":"https://x","created_timestamp":"soon"},{"match_data_url":"https://matches3.metatft.com/r.json","created_timestamp":9520000}]}"#;
    let p = parse_profile(json, "VN2", "A#1").unwrap();
    assert_eq!(p.matches[0].timeline_url, "https://matches3.metatft.com/r.json");
}

fn round(label: &str, outcome: RoundOutcome, before: u32, after: u32, gold: u32, rolls: u32) -> TimelineRound {
    TimelineRound { label: label.into(), pvp: true, outcome: Some(outcome), opponent: "Foe#1".into(), health_before: before, health: after, gold: Some(gold), level: 7, rolls, ..Default::default() }
}

#[test]
fn summary_counts_phases_streaks_and_rolls() {
    use RoundOutcome::{Loss, Win};
    let mut rounds = vec![
        round("2-1", Loss, 100, 94, 10, 0),
        round("2-2", Loss, 94, 88, 20, 0),
        round("2-3", Loss, 88, 80, 30, 0),
        TimelineRound { label: "2-7".into(), health_before: 80, health: 80, gold: Some(40), ..Default::default() },
        round("3-1", Loss, 80, 70, 50, 2),
        round("3-2", Win, 70, 70, 50, 5),
        round("5-1", Loss, 70, 40, 65, 1),
    ];
    let hit = |unit: &str, total: u32| UnitDamage { unit: unit.into(), total, ..Default::default() };
    rounds[4].damage = vec![hit("jax", 900), hit("jax", 100), hit("vi", 950)];
    rounds[5].damage = vec![hit("jax", 3000)];
    let t = MatchTimeline { riot_id: "Me#1".into(), rounds };
    let s = summarize_timeline(&t);
    assert_eq!(s.phases.iter().map(|p| (p.wins, p.fights)).collect::<Vec<_>>(), [(0, 3), (1, 2), (0, 1)]);
    let mvp = s.phases[1].mvp.clone().unwrap();
    assert_eq!((mvp.unit.as_str(), mvp.average, mvp.best), ("jax", 2000, 3000));
    assert_eq!((s.rolls, s.richest, s.worst_loss), (8, Some(6), Some(6)));
    // The monster round does not break the losing streak.
    assert_eq!(s.loss_streak.map(|l| (l.from, l.to, l.fights)), Some((0, 4, 4)));
    let notes = timeline_notes(&t);
    assert!(notes.iter().any(|n| n.tone == NoteTone::Bad && n.text.contains("4 trận") && n.text.contains("30 máu")));
    assert!(notes.iter().any(|n| n.tone == NoteTone::Warn && n.text.contains("5-1") && n.text.contains("65 vàng")));
    assert!(notes.iter().any(|n| n.text.contains("trước Foe,") && n.text.contains("30 máu")));
}

#[test]
fn standing_lines_end_at_elimination_and_break_ties_by_final_place() {
    let at = |label: &str, hp: [u32; 3]| TimelineRound {
        label: label.into(),
        standings: ["A", "B", "C"].iter().zip(hp).map(|(n, health)| Standing { riot_id: n.to_string(), health }).collect(),
        ..Default::default()
    };
    let t = MatchTimeline { riot_id: "A".into(), rounds: vec![at("1-3", [100, 100, 100]), at("2-1", [100, 100, 90]), at("2-2", [50, 60, 0]), at("2-3", [40, 60, 0])] };
    let place = |id: &str| Some(if id == "B" { 1 } else if id == "A" { 2 } else { 3 });
    let lines = standing_lines(&t, &place);
    let of = |id: &str| lines.iter().find(|l| l.riot_id == id).unwrap().points.clone();
    assert_eq!(of("B"), [(1, 100, 1), (2, 60, 1), (3, 60, 1)]);
    assert_eq!(of("A"), [(1, 100, 2), (2, 50, 2), (3, 40, 2)]);
    assert_eq!(of("C"), [(1, 90, 3), (2, 0, 3)]);
}

/// Local check over real recordings (`TFT_RECORDINGS_DIR`, one JSON per file), not part of CI.
#[test]
#[ignore = "needs local recordings"]
fn every_local_recording_parses() {
    let dir = std::env::var("TFT_RECORDINGS_DIR").expect("TFT_RECORDINGS_DIR");
    let mut n = 0;
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let body = std::fs::read_to_string(entry.path()).unwrap();
        let t = parse_match_timeline(&body, 5).unwrap_or_else(|e| panic!("{}: {e:#}", entry.path().display()));
        let levels: Vec<u8> = t.rounds.iter().map(|r| r.level).collect();
        let s = summarize_timeline(&t);
        println!("{} rounds, levels {levels:?}, rolls {}, no level {}, no board {}", t.rounds.len(), s.rolls, levels.iter().filter(|l| **l == 0).count(), t.rounds.iter().filter(|r| r.stage() > 1 && r.board.is_empty()).count());
        n += 1;
    }
    assert!(n > 0);
}
