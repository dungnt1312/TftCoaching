//! Trait detail: request URLs, parsing and ranking, on small synthetic answers shaped like
//! MetaTFT's `trait_detail` and explorer `items_unique`.

use tft_core::meta_snapshot::{CompStats, TraitStat};
use tft_core::meta_stats_filter::StatsFilter;
use tft_core::metatft_explorer_result::parse_breakdown;
use tft_core::trait_detail_client::{detail_url, fetch_trait_detail, items_url};
use tft_core::trait_detail_raw::{RawTraitDetail, TraitDetailRaw};
use tft_core::trait_detail_stats::{all_breakpoints, compute_trait_detail};

/// 8000 boards, average place 4.5.
const DETAIL: &str = r#"{"overall":[{"places":[1000,1000,1000,1000,1000,1000,1000,1000]}],
"units":[{"units":"DA_Core19","count":8400,"places":[1050,1050,1050,1050,1050,1050,1050,1050]},
 {"units":"DA_Strong19","count":800,"places":[400,200,100,50,20,10,10,10]},
 {"units":"DA_Weak19","count":800,"places":[10,10,10,20,50,100,200,400]},
 {"units":"DA_Rare19","count":10,"places":[10,0,0,0,0,0,0,0]},
 {"units":"DA_Unknown19","count":800,"places":[800,0,0,0,0,0,0,0]},
 {"units":null,"places":null}],
"traits":[],"updated":1,"tft_set":"TFTSet19"}"#;

const ITEMS: &str = r#"{"data":[{"items_unique":null,"placement_count":[4,0,0,0,0,0,0,0]},
 {"items_unique":"DA_GoodItem-1","placement_count":[300,200,100,100,50,20,20,10]},
 {"items_unique":"DA_GoodItem-2","placement_count":[90,0,0,0,0,0,0,0]},
 {"items_unique":"DA_PlainItem-1","placement_count":[100,100,100,100,100,100,100,100]},
 {"items_unique":"DA_Component_X-1","placement_count":[900,0,0,0,0,0,0,0]}]}"#;

fn raw() -> TraitDetailRaw {
    let items = parse_breakdown(&serde_json::from_str(ITEMS).unwrap(), "items_unique", 8000);
    TraitDetailRaw { detail: serde_json::from_str::<RawTraitDetail>(DETAIL).unwrap(), items: Some(items) }
}

#[test]
fn urls_ask_for_one_breakpoint_or_all_of_them() {
    let f = StatsFilter::default();
    let base = f.query();
    assert_eq!(detail_url("DA_Test19", None, &f), format!("https://api-hc.metatft.com/tft-stat-api/trait_detail?{base}&trait=DA_Test19"));
    assert!(detail_url("DA_Test19", Some(2), &f).ends_with("&trait=DA_Test19_2"));
    assert!(items_url("DA_Test19", None, 3, &f).ends_with("&trait=DA_Test19_1,DA_Test19_2,DA_Test19_3"));
    assert!(items_url("DA_Test19", Some(2), 3, &f).ends_with("&trait=DA_Test19_2"));
}

#[test]
fn bad_ids_never_reach_the_network() {
    for id in ["", "DA_X&queue=1", "../x"] {
        assert!(fetch_trait_detail(id, None, 1, StatsFilter::default(), false).is_err(), "{id:?}");
    }
}

#[test]
fn ranks_units_against_the_traits_own_average() {
    let d = compute_trait_detail(&raw(), &|id| id != "DA_Unknown19", &|_| true);
    assert_eq!(d.games, 8000);
    assert!((d.avg_place - 4.5).abs() < 1e-9);
    let ids: Vec<&str> = d.units.iter().map(|u| u.id.as_str()).collect();
    assert_eq!(ids, ["DA_Strong19", "DA_Core19", "DA_Weak19"], "rare and unknown units are dropped");
    let strong = &d.units[0];
    assert!((strong.share - 0.1).abs() < 1e-9);
    // (400·1 + 200·2 + 100·3 + 50·4 + 20·5 + 10·6 + 10·7 + 10·8) / 800
    assert!((strong.avg_place - 2.0125).abs() < 1e-9 && (strong.place_change + 2.4875).abs() < 1e-9);
    assert!((strong.top4 - 0.9375).abs() < 1e-9);
    assert_eq!(d.units[1].share, 1., "duplicate copies never show more than 100%");
}

#[test]
fn items_are_filtered_and_a_failed_request_is_told_apart_from_no_items() {
    let wanted = |id: &str| !id.contains("Component");
    let d = compute_trait_detail(&raw(), &|_| true, &wanted);
    let ids: Vec<&str> = d.items.as_ref().unwrap().iter().map(|i| i.id.as_str()).collect();
    assert_eq!(ids, ["DA_GoodItem", "DA_PlainItem"]);
    let failed = TraitDetailRaw { items: None, ..raw() };
    assert_eq!(compute_trait_detail(&failed, &|_| true, &wanted).items, None);
}

#[test]
fn empty_answer_gives_an_empty_view() {
    let empty = TraitDetailRaw { detail: serde_json::from_str("{}").unwrap(), items: Some(Vec::new()) };
    let d = compute_trait_detail(&empty, &|_| true, &|_| true);
    assert_eq!((d.games, d.units.len(), d.items), (0, 0, Some(Vec::new())));
}

#[test]
fn breakpoints_add_up_weighted_by_games() {
    let stat = |tier, games, avg_place, play_rate| TraitStat { id: "DA_Test19".into(), tier, stats: CompStats { games, avg_place, top4: 0.5, win: 0.1 }, play_rate };
    let (all, play_rate) = all_breakpoints(&[stat(1, 300., 5., 0.03), stat(2, 100., 3., 0.01)]).unwrap();
    assert_eq!(all.games, 400.);
    assert!((all.avg_place - 4.5).abs() < 1e-9 && (all.top4 - 0.5).abs() < 1e-9);
    assert!((play_rate - 0.04).abs() < 1e-9);
    assert!(all_breakpoints(&[]).is_none());
}
