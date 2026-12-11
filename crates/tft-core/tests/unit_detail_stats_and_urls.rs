//! Champion detail view: URL building and scoring, against trimmed real `unit_detail_*` answers
//! (Rakan, rank Emerald+, 3 days).

use tft_core::meta_stats_filter::StatsFilter;
use tft_core::unit_detail_client::{items_url, overall_url};
use tft_core::unit_detail_raw::{RawItems, RawOverall, UnitDetailRaw};
use tft_core::unit_detail_stats::*;

fn raw() -> UnitDetailRaw {
    let overall: RawOverall = serde_json::from_str(include_str!("fixtures/unit_detail_overall.json")).expect("overall fixture");
    let items: RawItems = serde_json::from_str(include_str!("fixtures/unit_detail_items.json")).expect("items fixture");
    UnitDetailRaw { overall, items }
}

#[test]
fn urls_carry_filter_unit_and_chips() {
    let f = StatsFilter::default();
    let o = overall_url("DA_Rakan19", &f);
    assert!(o.starts_with("https://api-hc.metatft.com/tft-stat-api/unit_detail_overall?queue=1100&patch=current&days=3"));
    assert!(o.ends_with("&unit=DA_Rakan19"));
    let default_items = items_url("DA_Rakan19", &f, &UnitDetailQuery::default());
    assert!(default_items.ends_with("&unit=DA_Rakan19&num_items=3"));
    let q = UnitDetailQuery { stars: vec![3, 2, 3], num_items: 0, artifacts: false };
    assert!(items_url("DA_Rakan19", &f, &q).ends_with("&unit=DA_Rakan19&tier=2,3&artifact_count=0"));
}

#[test]
fn headline_distributions_and_position() {
    let d = compute_unit_detail(&raw(), &UnitDetailQuery::default(), &|_| true);
    assert!(d.games > 30_000);
    assert!((1.5..3.5).contains(&d.avg_place), "avg {}", d.avg_place);
    // Star shares add up to 1 and the 2★ rows beat 1★ (fixture: 2★ Rakan places better).
    let total: f64 = d.stars.iter().map(|s| s.share).sum();
    assert!((total - 1.).abs() < 1e-9);
    assert_eq!(d.stars.iter().map(|s| s.key).collect::<Vec<_>>(), vec![1, 2]);
    assert!(d.stars[1].avg_place < d.stars[0].avg_place);
    assert_eq!(d.num_items.iter().map(|s| s.key).collect::<Vec<_>>(), vec![0, 1, 2, 3]);
    // Top cells 19, 16, 17 are all front-middle row (15-21).
    assert_eq!(d.cells[0].0, 19);
    assert_eq!(d.position, Some(PositionHint::FrontMiddle));
}

#[test]
fn change_vs_previous_patch_and_pick_rate() {
    let d = compute_unit_detail(&raw(), &UnitDetailQuery::default(), &|_| true);
    let delta = d.delta.expect("two patches in the fixture");
    assert_eq!(delta.vs_patch, "19.1b");
    // Newest patch day 1: 1616 boards of 41312 games x 8 = 0.31.
    assert!((d.pick_rate.unwrap() - 0.313).abs() < 0.005);
    assert!(delta.avg_place.abs() < 1.);
    // Trend is oldest day first.
    assert!(d.trend.windows(2).all(|w| w[0].day >= w[1].day));
}

#[test]
fn builds_and_items_are_scored_and_filtered() {
    let known = |id: &str| id != "DA_Bloodthirster";
    let d = compute_unit_detail(&raw(), &UnitDetailQuery::default(), &known);
    assert!(!d.builds.is_empty() && !d.items.is_empty());
    assert!(d.builds.windows(2).all(|w| w[0].score >= w[1].score));
    assert!(d.builds.iter().all(|b| b.items.len() == 3 && b.items.iter().all(|i| known(i))));
    // The second copy of an item never becomes its own row, unknown items are dropped.
    assert!(d.items.iter().all(|i| i.items[0] != "DA_ThiefsGloves" || i.games > 100));
    assert!(d.items.iter().all(|i| i.items[0] != "DA_Bloodthirster"));
    assert!(d.items.iter().all(|i| i.games != 25));
    assert!(d.items.iter().any(|i| matches!(i.tier, 'S' | 'A')));
    for r in d.builds.iter().chain(&d.items) {
        assert!((0. ..=1.).contains(&r.win) && r.top4 >= r.win && r.share > 0.);
    }
    // Place change = (avg + 1.282 se) - others: a clearly better-than-average build is negative.
    let best = d.builds.iter().min_by(|a, b| a.place_change.total_cmp(&b.place_change)).unwrap();
    assert!(best.place_change < 0.);
}

#[test]
fn empty_answers_give_an_empty_view_not_a_panic() {
    let d = compute_unit_detail(&UnitDetailRaw::default(), &UnitDetailQuery::default(), &|_| true);
    assert_eq!(d, UnitDetailData::default());
    let lenient: RawOverall = serde_json::from_str(r#"{"levels":null,"dates":[{"day":1,"patch":null,"places":[1]}],"position":[{"position":"x","count":null}]}"#).unwrap();
    let d = compute_unit_detail(&UnitDetailRaw { overall: lenient, items: RawItems::default() }, &UnitDetailQuery::default(), &|_| true);
    assert!(d.cells.is_empty() && d.position.is_none() && d.pick_rate.is_none());
}
