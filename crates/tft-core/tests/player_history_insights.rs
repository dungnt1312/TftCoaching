//! Match-history insights: round labels, trend, level / stage / patch / comp buckets, streaks and
//! best / worst game picking.

use tft_core::meta_snapshot::{CompStats, MetaComp, MetaSnapshot};
use tft_core::player_history_insights::{HistoryInsights, history_insights, round_label, round_stage};
use tft_core::player_profile::{MatchUnit, PlayerMatch};

fn snapshot() -> MetaSnapshot {
    let comp = |id: &str, units: [&str; 4], avg: f64| MetaComp {
        id: id.into(),
        title: id.into(),
        units: units.iter().map(|u| u.to_string()).collect(),
        stats: CompStats { games: 1000., avg_place: avg, top4: 0.5, win: 0.1 },
        ..Default::default()
    };
    MetaSnapshot {
        comps: vec![comp("A", ["a1", "a2", "a3", "a4"], 4.0), comp("B", ["b1", "b2", "b3", "b4"], 4.3)],
        ..Default::default()
    }
}

fn game(placement: u8) -> PlayerMatch {
    PlayerMatch { placement, ..Default::default() }
}

fn board(ids: [&str; 4]) -> Vec<MatchUnit> {
    ids.iter().map(|id| MatchUnit { id: id.to_string(), stars: 2, items: vec![] }).collect()
}

fn run(games: &[PlayerMatch]) -> HistoryInsights {
    let refs: Vec<&PlayerMatch> = games.iter().collect();
    history_insights(&refs, &snapshot())
}

fn placements(ps: &[u8]) -> Vec<PlayerMatch> {
    ps.iter().map(|&p| game(p)).collect()
}

#[test]
fn round_labels_and_stages() {
    let table = [(0, "?"), (1, "1-1"), (4, "1-4"), (5, "2-1"), (11, "2-7"), (12, "3-1"), (34, "6-2")];
    for (round, label) in table {
        assert_eq!(round_label(round), label, "round {round}");
    }
    let stages = [(0, 0), (1, 1), (4, 1), (5, 2), (11, 2), (12, 3), (34, 6)];
    for (round, stage) in stages {
        assert_eq!(round_stage(round), stage, "round {round}");
    }
}

#[test]
fn empty_and_invalid_input_gives_default() {
    assert_eq!(run(&[]), HistoryInsights::default());
    assert_eq!(run(&placements(&[0, 9])), HistoryInsights::default());
}

#[test]
fn trend_is_chronological_with_rolling_average() {
    // newest-first input: 1 is the newest game.
    let r = run(&placements(&[1, 3, 5, 7, 8, 2]));
    let got: Vec<u8> = r.trend.iter().map(|t| t.placement).collect();
    assert_eq!(got, vec![2, 8, 7, 5, 3, 1]);
    assert_eq!(r.trend[0].rolling_avg, 2.0);
    assert_eq!(r.trend[1].rolling_avg, 5.0);
    assert_eq!(r.trend[4].rolling_avg, 5.0); // (2+8+7+5+3)/5
    assert_eq!(r.trend[5].rolling_avg, 4.8); // (8+7+5+3+1)/5 — window slides
}

#[test]
fn level_stage_and_patch_buckets_are_ordered() {
    let mk = |placement, level, last_round, patch: &str| PlayerMatch { placement, level, last_round, patch: patch.into(), ..Default::default() };
    let games = vec![
        mk(2, 9, 34, "19.10"),
        mk(6, 8, 25, "19.2"),
        mk(4, 8, 27, "19.2"),
        mk(8, 7, 19, "19.1"),
        mk(5, 0, 0, ""),
    ];
    let r = run(&games);

    let levels: Vec<(&str, u32)> = r.by_level.iter().map(|b| (b.label.as_str(), b.games)).collect();
    assert_eq!(levels, vec![("Cấp 7", 1), ("Cấp 8", 2), ("Cấp 9", 1)]);
    assert_eq!(r.by_level[1].avg_place, 5.0);
    assert_eq!(r.by_level[1].top4_rate, 50.0);

    // rounds 19, 25 → stage 4; 27 → 5; 34 → 6; unknown skipped.
    let stages: Vec<(&str, u32)> = r.by_stage.iter().map(|b| (b.label.as_str(), b.games)).collect();
    assert_eq!(stages, vec![("Giai đoạn 4", 2), ("Giai đoạn 5", 1), ("Giai đoạn 6", 1)]);

    // numeric compare: 19.10 > 19.2 > 19.1; empty patch skipped.
    let patches: Vec<&str> = r.by_patch.iter().map(|b| b.label.as_str()).collect();
    assert_eq!(patches, vec!["19.10", "19.2", "19.1"]);
    assert_eq!(r.by_patch[1].games, 2);
}

#[test]
fn comp_buckets_include_off_meta_and_sort_by_games() {
    let mk = |placement, ids| PlayerMatch { placement, units: board(ids), ..Default::default() };
    let games = vec![
        mk(1, ["b1", "b2", "b3", "b4"]),
        mk(6, ["a1", "a2", "a3", "a4"]),
        mk(2, ["a1", "a2", "a3", "a4"]),
        mk(7, ["x1", "x2", "x3", "x4"]),
        mk(8, ["y1", "y2", "y3", "y4"]),
    ];
    let r = run(&games);
    assert_eq!(r.comps.len(), 3);
    // Tie on games (2): better average (A, 4.0) before off-meta (7.5).
    assert_eq!((r.comps[0].comp, r.comps[0].games), (Some(0), 2));
    assert_eq!(r.comps[0].avg_place, 4.0);
    assert_eq!(r.comps[0].top4_rate, 50.0);
    assert_eq!(r.comps[0].meta_avg_place, Some(4.0));
    assert_eq!((r.comps[1].comp, r.comps[1].games), (None, 2));
    assert_eq!(r.comps[1].meta_avg_place, None);
    assert_eq!(r.comps[1].avg_place, 7.5);
    assert_eq!(r.comps[1].top4_rate, 0.0);
    assert_eq!((r.comps[2].comp, r.comps[2].games), (Some(1), 1));
    assert_eq!(r.comps[2].meta_avg_place, Some(4.3));
}

#[test]
fn comp_ties_prefer_better_average() {
    let mk = |placement, ids| PlayerMatch { placement, units: board(ids), ..Default::default() };
    let r = run(&[mk(7, ["a1", "a2", "a3", "a4"]), mk(1, ["b1", "b2", "b3", "b4"])]);
    assert_eq!(r.comps[0].comp, Some(1));
    assert_eq!(r.comps[1].comp, Some(0));
}

#[test]
fn streaks_current_and_best() {
    // newest-first: three top-4 now, before that a long bottom-4 run, then top 4s.
    let r = run(&placements(&[1, 2, 4, 5, 6, 7, 8, 3, 1]));
    assert_eq!(r.streaks.current, 3);
    assert_eq!(r.streaks.worst_bot4, 4);
    assert_eq!(r.streaks.best_top4, 3);

    let r = run(&placements(&[8, 5, 1, 2, 3, 4, 2]));
    assert_eq!(r.streaks.current, -2);
    assert_eq!(r.streaks.best_top4, 5);
    assert_eq!(r.streaks.worst_bot4, 2);
}

#[test]
fn best_and_worst_game_tie_breaks() {
    let mk = |placement, lp| PlayerMatch { placement, lp_delta: lp, ..Default::default() };
    // index: 0 newest. Two 1sts: higher LP wins; two 8ths: lower LP wins.
    let r = run(&[mk(1, Some(20)), mk(8, Some(-30)), mk(1, Some(35)), mk(8, Some(-45)), mk(4, None)]);
    assert_eq!(r.best_game, Some(2));
    assert_eq!(r.worst_game, Some(3));

    // Equal LP: newest (lowest index) wins.
    let r = run(&[mk(3, Some(5)), mk(2, Some(5)), mk(2, Some(5)), mk(7, None), mk(7, None)]);
    assert_eq!(r.best_game, Some(1));
    assert_eq!(r.worst_game, Some(3));
}

#[test]
fn best_worst_indices_ignore_invalid_but_keep_slice_positions() {
    let r = run(&placements(&[0, 5, 0, 3]));
    assert_eq!(r.best_game, Some(3));
    assert_eq!(r.worst_game, Some(1));
}
