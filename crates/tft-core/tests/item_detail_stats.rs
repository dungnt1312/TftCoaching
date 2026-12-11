//! Item detail numbers against a trimmed real MetaTFT answer (Slayer Emblem, 19.1c, Platinum+).
//! Expected values are the ones MetaTFT's own page printed for the same data.

use tft_core::item_detail_client::{detail_url, stages_url};
use tft_core::item_detail_raw::{ItemDetailRaw, RawItemDetail, RawItemStages};
use tft_core::item_detail_stats::compute_item_detail;
use tft_core::meta_stats_filter::StatsFilter;

const DETAIL: &str = r#"{"dates":[
 {"itemName":"DA_Mosher19_Emblem","day":1,"patch":["19.1","c"],"places":[2281,1573,1253,966,733,650,549,489]},
 {"itemName":"DA_Mosher19_Emblem","day":2,"patch":["19.1","c"],"places":[20344,14896,10558,8236,7006,5691,5007,4155]},
 {"itemName":"DA_Mosher19_Emblem","day":3,"patch":["19.1","b"],"places":[2590,1838,1235,1006,834,757,615,504]},
 {"itemName":"DA_Mosher19_Emblem","day":3,"patch":["19.1","c"],"places":[16697,12127,8505,6836,5663,4788,4074,3335]},
 {"itemName":"DA_Mosher19_Emblem","day":4,"patch":["19.1","b"],"places":[18200,12300,8362,6711,5768,4846,4172,3468]}],
"games":[{"patch":["19.1","c"],"day":1,"count":182936},{"patch":["19.1","c"],"day":2,"count":1608408},
 {"patch":["19.1","b"],"day":3,"count":186568},{"patch":["19.1","c"],"day":3,"count":1251036},{"patch":["19.1","b"],"day":4,"count":1228120}],
"units":[{"unit":"DA_Gnar19","places":[17,21,20,17,31,27,31,42]},{"unit":"DA_Mel19","places":[3764,2777,1764,1065,701,464,370,217]},
 {"unit":"DA_Samira19","places":[26,19,18,21,16,13,29,84]},{"unit":"DA_Vladimir19","places":[8475,6235,3946,2548,1714,1219,907,621]},
 {"unit":"DA_Unknown19","places":[900,0,0,0,0,0,0,0]}],
"units_overall":[{"unit":"DA_Gnar19","places":[31605,46236,47259,44084,41619,38195,36920,38177]},
 {"unit":"DA_Mel19","places":[106690,111915,114656,112224,108400,100357,91663,78950]},
 {"unit":"DA_Samira19","places":[10125,11756,11834,11667,12384,13478,15197,19869]},
 {"unit":"DA_Vladimir19","places":[58398,51696,50106,49522,49103,46858,42980,35751]}],
"updated":1796961724389}"#;

const STAGES: &str = r#"{"stage":[{"stage":"2","count":22185,"win":13862},{"stage":"3","count":31261,"win":16317},{"stage":"4","count":39787,"win":19687}],
"stage_games":[{"stage":"2","count":1849536,"win":913053},{"stage":"3","count":1869514,"win":938951},{"stage":"4","count":1867337,"win":955075}],
"units_stage":[{"unit":"DA_Samira19","items":"DA_Mosher19_Emblem","stage":"3","count":4182,"win":1923},
 {"unit":"DA_Gnar19","items":"DA_Mosher19_Emblem","stage":"2","count":2234,"win":1486},
 {"unit":"DA_Samira19","items":"DA_Mosher19_Emblem","stage":"2","count":1783,"win":1059},
 {"unit":"DA_Mel19","items":"DA_Mosher19_Emblem","stage":2,"count":6,"win":4}]}"#;

fn raw() -> ItemDetailRaw {
    ItemDetailRaw { detail: serde_json::from_str::<RawItemDetail>(DETAIL).unwrap(), stages: serde_json::from_str::<RawItemStages>(STAGES).unwrap() }
}

fn known(id: &str) -> bool {
    id != "DA_Unknown19"
}

#[test]
fn header_matches_metatft_page() {
    let d = compute_item_detail(&raw(), &known);
    assert!((d.latest_avg_place.unwrap() - 3.34).abs() < 0.005, "{:?}", d.latest_avg_place);
    // 8,494 boards of 182,936 games on day 1 Ã¢â€ â€™ 4.6%.
    assert!((d.pick_rate.unwrap() - 0.046).abs() < 0.0006, "{:?}", d.pick_rate);
    let delta = d.delta.unwrap();
    assert_eq!(delta.vs_patch, "19.1b");
    assert!((delta.avg_place - 0.03).abs() < 0.01, "{}", delta.avg_place);
    assert!((delta.pick_rate + 0.004).abs() < 0.0015, "{}", delta.pick_rate);
    assert!(d.games > 0 && d.top4 > 0.5 && d.win > 0.1);
}

#[test]
fn holders_use_change_against_games_without_the_item() {
    let d = compute_item_detail(&raw(), &known);
    let mel = d.holders.iter().find(|h| h.unit == "DA_Mel19").unwrap();
    assert!((mel.avg_place - 2.65).abs() < 0.005);
    assert!((mel.place_change + 1.66).abs() < 0.006, "{}", mel.place_change);
    assert!((mel.play_rate - 0.013).abs() < 0.001, "{}", mel.play_rate);
    let vlad = d.holders.iter().find(|h| h.unit == "DA_Vladimir19").unwrap();
    assert!((vlad.place_change + 1.60).abs() < 0.006, "{}", vlad.place_change);
    // Unknown units never show; Mel and Vladimir (big gains) lead, Gnar / Samira (worse with it) trail.
    assert!(d.holders.iter().all(|h| h.unit != "DA_Unknown19"));
    assert!(d.holders[..2].iter().all(|h| h.unit == "DA_Mel19" || h.unit == "DA_Vladimir19"));
    assert!(d.holders[2..].iter().all(|h| h.place_change > 0.));
}

#[test]
fn stages_and_stage_holders() {
    let d = compute_item_detail(&raw(), &known);
    let s2 = &d.stages[0];
    assert_eq!(s2.stage, 2);
    assert!((s2.round_win - 0.625).abs() < 0.001);
    assert!((s2.play_rate.unwrap() - 0.012).abs() < 0.0005);
    assert!(s2.base_round_win > 0.49 && s2.base_round_win < 0.5);
    let at2: Vec<_> = d.holders_at(2).map(|h| h.unit.as_str()).collect();
    assert_eq!(at2, ["DA_Gnar19", "DA_Samira19", "DA_Mel19"]);
    assert!((d.holders_at(2).next().unwrap().round_win - 0.665).abs() < 0.001);
}

#[test]
fn headline_ignores_the_old_patch_on_a_patch_change_day() {
    let mut r = raw();
    // Day 1 also has a few old-patch games with terrible placements: the headline must stay on 19.1c.
    r.detail.dates.push(serde_json::from_str(r#"{"day":1,"patch":["19.1","b"],"places":[0,0,0,0,0,0,0,500]}"#).unwrap());
    r.detail.games.push(serde_json::from_str(r#"{"day":1,"patch":["19.1","b"],"count":5000}"#).unwrap());
    let d = compute_item_detail(&r, &known);
    assert!((d.latest_avg_place.unwrap() - 3.34).abs() < 0.005, "{:?}", d.latest_avg_place);
    assert!((d.pick_rate.unwrap() - 0.046).abs() < 0.0006);
}

#[test]
fn holder_without_overall_games_is_skipped() {
    let mut r = raw();
    r.detail.units_overall.retain(|u| u.unit != "DA_Mel19");
    let d = compute_item_detail(&r, &known);
    assert!(d.holders.iter().all(|h| h.unit != "DA_Mel19"));
    assert!(d.holders.iter().all(|h| h.play_rate <= 1.));
}

#[test]
fn empty_answers_give_an_empty_view() {
    let d = compute_item_detail(&ItemDetailRaw::default(), &known);
    assert_eq!(d.games, 0);
    assert!(d.holders.is_empty() && d.stages.is_empty() && d.pick_rate.is_none() && d.delta.is_none());
}

#[test]
fn urls_carry_the_filter_and_item() {
    let f = StatsFilter::default();
    assert!(detail_url("DA_Mosher19_Emblem", &f).ends_with("&itemName=DA_Mosher19_Emblem"));
    assert!(stages_url("DA_Mosher19_Emblem", &f).contains("/item_stage_detail?"));
    assert!(stages_url("DA_Mosher19_Emblem", &f).ends_with("&item=DA_Mosher19_Emblem"));
}
