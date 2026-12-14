//! Explorer query → URL params and response parsing, against trimmed real MetaTFT responses.

use serde_json::Value;
use tft_core::meta_snapshot::MetaComp;
use tft_core::meta_stats_filter::StatsFilter;
use tft_core::metatft_explorer_client::explorer_url;
use tft_core::metatft_explorer_query::{ExplorerQuery, ItemCond, TraitCond, UnitCond};
use tft_core::metatft_explorer_result::*;

fn fixture(text: &str) -> Value {
    serde_json::from_str(text).expect("fixture json")
}

#[test]
fn query_params_cover_every_condition_kind() {
    let mut q = ExplorerQuery::default();
    assert!(q.is_empty() && q.params().is_empty());
    q.set_unit("DA_Thresh19", 1);
    q.set_unit("DA_Jhin19", 2);
    q.add_item("DA_InfinityEdge", Some("DA_Jhin19"));
    q.add_item("DA_InfinityEdge", Some("DA_Jhin19")); // duplicate ignored
    q.add_item("DA_Bloodthirster", None);
    q.set_trait("DA_Virtuosos19", 2, 3);
    q.level = Some(9);
    assert_eq!(
        q.params(),
        "&unit_unique=DA_Thresh19-1\
         &unit_tier_numitems_unique=DA_Jhin19-1_2_.*,DA_Jhin19-1_3_.*,DA_Jhin19-1_4_.*\
         &unit_item_unique=DA_Jhin19-1%26DA_InfinityEdge-1\
         &item_unique=DA_Bloodthirster-1\
         &trait=DA_Virtuosos19_2,DA_Virtuosos19_3\
         &level=9"
    );
    q.set_unit("DA_Jhin19", 1); // replaces, never duplicates
    assert_eq!(q.units.len(), 2);
    assert!(q.params().contains("&unit_unique=DA_Jhin19-1"));
}

#[test]
fn exclusions_negate_the_whole_value_once() {
    let mut q = ExplorerQuery::default();
    q.put_unit(UnitCond { excluded: true, ..UnitCond::new("DA_Thresh19", 1) });
    q.put_unit(UnitCond { excluded: true, ..UnitCond::new("DA_Jhin19", 3) });
    q.put_item(ItemCond { item: "DA_Bloodthirster".into(), on_unit: None, count: 1, excluded: true });
    q.put_item(ItemCond { item: "DA_InfinityEdge".into(), on_unit: Some("DA_Sona19".into()), count: 1, excluded: true });
    q.put_trait(TraitCond { id: "DA_Virtuosos19".into(), min_tier: 1, max_tier: 3, excluded: true });
    assert_eq!(
        q.params(),
        "&unit_unique=!DA_Thresh19-1\
         &unit_tier_numitems_unique=!DA_Jhin19-1_3_.*,DA_Jhin19-1_4_.*\
         &item_unique=!DA_Bloodthirster-1\
         &unit_item_unique=!DA_Sona19-1%26DA_InfinityEdge-1\
         &trait=!DA_Virtuosos19_1,DA_Virtuosos19_2,DA_Virtuosos19_3"
    );
    assert_eq!(q.main_unit(), None, "an excluded unit has no items / builds to show");
    q.set_unit("DA_Sona19", 1);
    assert_eq!(q.main_unit(), Some("DA_Sona19"));
    // Wanting an excluded item again flips the condition instead of being ignored.
    q.add_item("DA_Bloodthirster", None);
    assert!(q.params().contains("&item_unique=DA_Bloodthirster-1"));
    // Excluding a unit drops the items pinned on it.
    q.put_unit(UnitCond { excluded: true, ..UnitCond::new("DA_Sona19", 1) });
    assert_eq!(q.items.len(), 1);
}

#[test]
fn unit_star_and_item_count_pairs() {
    let param = |cond: UnitCond| {
        let mut q = ExplorerQuery::default();
        q.put_unit(cond);
        q.params()
    };
    let any_star = UnitCond::new("U", 1);
    assert_eq!(param(UnitCond { items: Some(0), ..any_star.clone() }), "&unit_tier_numitems_unique=U-1_.*_0");
    assert_eq!(param(UnitCond { items: Some(2), ..any_star.clone() }), "&unit_tier_numitems_unique=U-1_.*_2,U-1_.*_3");
    assert_eq!(param(UnitCond { exact_star: true, ..any_star.clone() }), "&unit_tier_numitems_unique=U-1_1_.*");
    assert_eq!(param(UnitCond { exact_star: true, items: Some(3), ..UnitCond::new("U", 2) }), "&unit_tier_numitems_unique=U-1_2_3");
    assert_eq!(param(UnitCond { items: Some(9), ..UnitCond::new("U", 3) }), "&unit_tier_numitems_unique=U-1_3_3,U-1_4_3");
    assert_eq!(param(any_star), "&unit_unique=U-1");
}

#[test]
fn url_carries_global_filter_and_compact_flags() {
    let url = explorer_url("units_unique", &StatsFilter::default(), &ExplorerQuery::default());
    assert!(url.starts_with("https://api-hc.metatft.com/tft-explorer-api/units_unique?queue=1100&patch=current&days=3&rank="));
    assert!(url.ends_with("&compact=true&formatnoarray=true"));
}

#[test]
fn total_stats_from_placement_counts() {
    let (stats, adjusted) = parse_total(&fixture(include_str!("fixtures/explorer_total.json"))).unwrap();
    assert!(!adjusted);
    assert_eq!(stats.games, 50739 + 45762 + 45238 + 45147 + 44793 + 42523 + 39416 + 34989);
    assert!((stats.avg_place - 4.2842).abs() < 0.001 && (stats.top4 - 0.5361).abs() < 0.001);
    assert!((stats.win - 50739. / stats.games as f64).abs() < 1e-9);
    assert!(parse_total(&fixture("{\"data\":[]}")).is_none());
    assert_eq!(ExplorerStats::from_counts(&[]).games, 0);
    assert_eq!(ExplorerStats::from_counts(&[0; 8]).avg_place, 0.);
}

#[test]
fn breakdown_keeps_single_copy_rows_sorted_by_placement() {
    let units = parse_breakdown(&fixture(include_str!("fixtures/explorer_units_unique.json")), "units_unique", 300_000);
    assert!(units.iter().all(|r| r.tier == 0 && !r.id.contains('-')));
    assert!(units.iter().any(|r| r.id == "DA_Thresh19"));
    assert!(units.windows(2).all(|w| w[0].stats.avg_place <= w[1].stats.avg_place));
    // Threshold: rows under 0.5% of the games (or 20) are noise.
    let strict = parse_breakdown(&fixture(include_str!("fixtures/explorer_units_unique.json")), "units_unique", 100_000_000);
    assert!(strict.is_empty());
    let items = parse_breakdown(&fixture(include_str!("fixtures/explorer_items_unique.json")), "items_unique", 300_000);
    assert!(items.iter().any(|r| r.id == "DA_AdaptiveHelm"));
}

#[test]
fn trait_rows_split_the_tier() {
    let traits = parse_breakdown(&fixture(include_str!("fixtures/explorer_traits.json")), "traits", 300_000);
    let v = traits.iter().find(|r| r.id == "DA_Virtuosos19" && r.tier == 2).expect("virtuosos tier 2");
    assert!(v.stats.games > 0);
    assert!(traits.iter().all(|r| r.tier >= 1));
}

#[test]
fn boards_parse_units_stars_items_and_drop_players() {
    let boards = parse_boards(&fixture(include_str!("fixtures/explorer_recent_matches.json")));
    assert_eq!(boards.len(), 3);
    let b = &boards[0];
    assert!((1..=8).contains(&b.placement) && b.level >= 5);
    let jhin = b.units.iter().find(|u| u.id == "DA_Jhin19").expect("jhin on board");
    assert_eq!(jhin.star, 2);
    assert_eq!(jhin.items, ["DA_Artifact_Fishbones", "DA_InfinityEdge", "DA_LastWhisper"]);
    assert!(b.traits.iter().any(|(id, tier)| id == "DA_Virtuosos19" && *tier == 2));
    assert!(parse_boards(&fixture("{}")).is_empty());
}

#[test]
fn boards_group_into_meta_comps() {
    let boards = parse_boards(&fixture(include_str!("fixtures/explorer_recent_matches.json")));
    let units: Vec<String> = boards[0].units.iter().map(|u| u.id.clone()).collect();
    let comp = |id: &str, units: Vec<String>| MetaComp { id: id.into(), units, ..Default::default() };
    let comps = [comp("far", vec!["A".into(), "B".into(), "C".into(), "D".into()]), comp("near", units.clone())];
    let shares = comps_of_boards(&boards[..1], &comps);
    assert_eq!(shares.len(), 1);
    assert_eq!(shares[0].comp_id, "near");
    assert_eq!(shares[0].boards, 1);
    assert_eq!(shares[0].avg_place, boards[0].placement as f64);
    assert!(comps_of_boards(&boards, &comps[..1]).is_empty());
}

#[test]
fn unit_items_keep_only_the_queried_unit() {
    let value = fixture(include_str!("fixtures/explorer_unit_items_unique.json"));
    let rows = parse_unit_items(&value, "DA_Thresh19", 300_000);
    assert!(!rows.is_empty());
    assert!(rows.iter().all(|r| !r.id.contains('&') && !r.id.contains("Thresh") && r.tier == 0));
    assert!(rows.iter().any(|r| r.id == "DA_GargoyleStoneplate"));
    assert!(parse_unit_items(&value, "DA_Nobody19", 300_000).is_empty());
}

#[test]
fn unit_builds_strip_the_unit_and_sort_by_games() {
    use tft_core::metatft_explorer_builds_comps::parse_unit_builds;
    let value = fixture(include_str!("fixtures/explorer_unit_builds.json"));
    let builds = parse_unit_builds(&value, "DA_Jhin19", 360_000);
    // The 20-game emblem build is under the 0.1% threshold (360 games).
    assert_eq!(builds.len(), 4);
    assert_eq!(builds[0].items, ["DA_Deathblade", "DA_InfinityEdge", "DA_LastWhisper"]);
    assert_eq!(builds[0].stats.games, 13543 + 12545 + 12978 + 12812 + 11940 + 10481 + 8429 + 5512);
    assert!(builds.windows(2).all(|w| w[0].stats.games >= w[1].stats.games));
    // Small query: the threshold falls to 20 games and the rare build is kept.
    assert_eq!(parse_unit_builds(&value, "DA_Jhin19", 1_000).len(), 5);
    // Rows of another unit are ignored.
    assert!(parse_unit_builds(&value, "DA_Thresh19", 1_000).is_empty());
}

#[test]
fn exact_comps_split_units_and_trait_tiers() {
    use tft_core::metatft_explorer_builds_comps::parse_exact_comps;
    let value = fixture(include_str!("fixtures/explorer_exact_comps.json"));
    let comps = parse_exact_comps(&value, 360_000);
    // Null key row dropped; all three real rows clear 360 games.
    assert_eq!(comps.len(), 3);
    let top = &comps[0];
    assert_eq!(top.units.len(), 8);
    assert_eq!(top.units[1], "DA_Jhin19");
    assert!(top.traits.contains(&("DA_Virtuosos19".to_string(), 2)));
    assert_eq!(top.traits.len(), 8);
    assert!((top.stats.avg_place - 5.74).abs() < 0.01);
    assert!(comps.windows(2).all(|w| w[0].stats.games >= w[1].stats.games));
    assert!(parse_exact_comps(&fixture("{\"data\":[]}"), 100).is_empty());
}

#[test]
fn item_sets_pin_duplicates_as_copy_counts() {
    let mut q = ExplorerQuery::default();
    q.set_unit("DA_Jhin19", 1);
    let set = ["DA_Deathblade", "DA_Deathblade", "DA_InfinityEdge"].map(String::from);
    q.add_item_set("DA_Jhin19", &set);
    assert_eq!(q.items.len(), 2);
    assert_eq!(q.params(), "&unit_unique=DA_Jhin19-1&unit_item_unique=DA_Jhin19-1%26DA_Deathblade-2&unit_item_unique=DA_Jhin19-1%26DA_InfinityEdge-1");
    q.add_item("DA_Deathblade", Some("DA_Jhin19")); // existing pair: count kept
    assert_eq!(q.items[0].count, 2);
}

#[test]
fn place_change_compares_with_the_boards_without_the_row() {
    // Live rows of 2026-12-14: Leona rows of a Dr. Mundo query (Platinum+, 3 days).
    let total = ExplorerStats::from_counts(&[165453, 113358, 104150, 99070, 98113, 99610, 103151, 93092]);
    let leona = ExplorerStats::from_counts(&[149194, 98106, 91222, 86176, 84207, 84199, 84746, 72491]);
    let change = leona.change_vs_rest(&total).unwrap();
    assert!((change + 0.635).abs() < 0.001, "{change}");
    // A row holding every board has nothing to compare with.
    assert_eq!(total.change_vs_rest(&total), None);
    assert_eq!(ExplorerStats::default().change_vs_rest(&total), None);
    let halves = [leona, ExplorerStats::from_counts(&[16259, 15252, 12928, 12894, 13906, 15411, 18405, 20601])];
    assert_eq!(ExplorerStats::sum(&halves), total);
}

#[test]
fn total_tells_the_games_before_the_conditions() {
    use tft_core::metatft_explorer_result::parse_sample_games;
    let value = fixture(r#"{"data":[{"placement_count":[1,1]}],"filter_adjustment":{"override_applied":false,"sample_size":5613375}}"#);
    assert_eq!(parse_sample_games(&value), Some(5613375));
    assert_eq!(parse_sample_games(&fixture(r#"{"data":[]}"#)), None);
}

#[test]
fn unit_variants_add_up_on_one_condition() {
    let mut q = ExplorerQuery::default();
    q.merge_unit(UnitCond::new("J", 2));
    q.merge_unit(UnitCond { items: Some(3), ..UnitCond::new("J", 1) });
    assert_eq!(q.units, [UnitCond { items: Some(3), ..UnitCond::new("J", 2) }]);
    q.merge_unit(UnitCond { excluded: true, ..UnitCond::new("J", 1) });
    assert_eq!(q.units, [UnitCond { excluded: true, ..UnitCond::new("J", 1) }], "an exclusion replaces the rest");
}
