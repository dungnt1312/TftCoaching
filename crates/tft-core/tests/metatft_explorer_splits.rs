//! Explorer "+1 Traits" / "Servers" / "Rank" splits against trimmed real MetaTFT responses.

use serde_json::Value;
use tft_core::meta_stats_filter::StatsFilter;
use tft_core::metatft_explorer_splits::*;

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/explorer_splits.json")).unwrap()
}

#[test]
fn extra_traits_split_id_and_spare_count() {
    let f = fixture();
    let rows = parse_extra_traits(&f["et"], 360_000);
    // Arcanist +2 (133 games) and +3 (1 game) are under the 0.1% threshold (360).
    assert_eq!(rows.len(), 2);
    assert_eq!((rows[0].key.as_deref(), rows[0].extra), (None, 0), "no spare unit = most played");
    assert_eq!((rows[1].key.as_deref(), rows[1].extra), (Some("DA_Hitmaker19"), 1));
    assert!(rows[1].stats.avg_place < rows[0].stats.avg_place);
    assert!(rows.iter().all(|r| r.popularity.is_none()));
    assert_eq!(parse_extra_traits(&f["et"], 1_000).len(), 3, "small query keeps the 133-game row");
}

#[test]
fn servers_get_popularity_against_the_baseline() {
    let f = fixture();
    let rows = parse_group_split(&f["srv"], Some(&f["srv0"]), SplitKind::Server);
    assert_eq!(rows.iter().map(|r| r.key.as_deref().unwrap()).collect::<Vec<_>>(), ["VN2", "KR", "EUW1", "RU"]);
    let games = |r: &SplitRow| r.stats.games as f64;
    let total: f64 = rows.iter().map(games).sum();
    let base = |n: f64| n * 8.;
    let base_total = base(35243.) + base(102788.) + base(1087.) + base(168297.);
    let vn = &rows[0];
    let expected = (games(vn) / base(168297.)) / (total / base_total);
    assert!((vn.popularity.unwrap() - expected).abs() < 0.01, "{:?} vs {expected}", vn.popularity);
    assert!((rows.iter().map(|r| r.share).sum::<f64>() - 1.).abs() < 1e-9);
    // No baseline → no popularity, rows still there.
    assert!(parse_group_split(&f["srv"], None, SplitKind::Server).iter().all(|r| r.popularity.is_none()));
}

#[test]
fn ranks_go_low_to_high_with_unknown_last() {
    let f = fixture();
    let rows = parse_group_split(&f["rk"], Some(&f["rk0"]), SplitKind::Rank);
    // Challenger has 12 games (< 20) and is dropped.
    assert_eq!(rows.iter().map(|r| r.key.as_deref().unwrap()).collect::<Vec<_>>(), ["BRONZE", "GOLD", "UNKNOWN"]);
    assert!(rows[2].popularity.is_none(), "no baseline row for unknown rank");
    assert!(rows[0].popularity.unwrap() > 0.);
}

#[test]
fn split_kinds_and_rank_free_filter() {
    assert_eq!(SplitKind::from_key("rank"), Some(SplitKind::Rank));
    assert_eq!(SplitKind::from_key("x"), None);
    assert!(SplitKind::Rank.all_ranks() && !SplitKind::Server.all_ranks());
    assert!(!SplitKind::ExtraTraits.has_baseline() && SplitKind::Server.has_baseline());
    assert_eq!(StatsFilter::default().query_all_ranks(), "queue=1100&patch=current&days=3&permit_filter_adjustment=true");
}

#[test]
fn split_reference_average_is_games_weighted() {
    let f = fixture();
    let rows = parse_group_split(&f["rk"], Some(&f["rk0"]), SplitKind::Rank);
    let games: u64 = rows.iter().map(|r| r.stats.games).sum();
    let expected = rows.iter().map(|r| r.stats.avg_place * r.stats.games as f64).sum::<f64>() / games as f64;
    assert!((rows_avg_place(&rows).unwrap() - expected).abs() < 1e-9);
    assert_eq!(rows_avg_place(&[]), None);
}
