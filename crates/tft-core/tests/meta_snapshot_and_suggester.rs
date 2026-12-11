//! Snapshot normalization, GEP board parsing and comp ranking against a trimmed real MetaTFT
//! response (Set 19, patch 19.1c, captured 2026-12-10) and GEP payloads from Overwolf's docs.

use serde_json::json;
use tft_core::comp_suggester::suggest;
use tft_core::gep_player_state::{GepStateAccumulator, OwnedUnit, PlayerState};
use tft_core::item_allocation::ItemOwnership;
use tft_core::meta_snapshot::{CompTier, Difficulty, MetaSnapshot, stats_from_places};
use tft_core::meta_snapshot_builder::build_snapshot;
use tft_core::meta_stats_filter::StatsFilter;
use tft_core::metatft_raw_models::RawSources;

fn fixture<T: serde::de::DeserializeOwned>(name: &str) -> T {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn snapshot() -> MetaSnapshot {
    let raw = RawSources {
        patch: fixture("patch.json"),
        comps: fixture("comps_data.json"),
        comp_stats: fixture("comps_stats.json"),
        lookup: fixture("lookup.json"),
        ..Default::default()
    };
    build_snapshot(raw, 1, StatsFilter::default())
}

fn unit(name: &str, star: u8, items: &[&str]) -> OwnedUnit {
    OwnedUnit { name: name.into(), star, items: items.iter().map(|s| s.to_string()).collect() }
}

#[test]
fn stats_come_from_place_counts() {
    let s = stats_from_places(&[1., 1., 1., 1., 1., 1., 1., 1., 8.]).unwrap();
    assert_eq!(s.games, 8.);
    assert!((s.avg_place - 4.5).abs() < 1e-9);
    assert!((s.top4 - 0.5).abs() < 1e-9);
    assert!((s.win - 0.125).abs() < 1e-9);
    assert!(stats_from_places(&[0.; 9]).is_none());
    assert!(stats_from_places(&[1., 2.]).is_none());
}

#[test]
fn snapshot_normalizes_real_metatft_data() {
    let snap = snapshot();
    assert_eq!(snap.patch, "19.1c");
    assert_eq!(snap.set_name, "TFTSet19");
    assert_eq!(snap.comps.len(), 5);
    // Sorted best (lowest average placement) first.
    assert!(snap.comps.windows(2).all(|w| w[0].stats.avg_place <= w[1].stats.avg_place));

    let virtuosos = snap.comps.iter().find(|c| c.id == "430000").unwrap();
    assert!(virtuosos.title.ends_with("Jhin"), "title = {}", virtuosos.title);
    assert_eq!(virtuosos.units.len(), 9);
    assert!(virtuosos.traits.contains(&("DA_Jazz19".to_string(), 2)));
    assert_eq!(virtuosos.carries[0].unit, "DA_Thresh19");
    assert_eq!(virtuosos.carries[0].items.len(), 3);
    assert_eq!(virtuosos.levelling.as_deref(), Some("Fast 8"));
    assert!((virtuosos.stats.top4 - 106443. / 192724.).abs() < 1e-6);

    assert_eq!(snap.unit_name("DA_Thresh19"), "Thresh");
    assert_eq!(snap.unit_cost("DA_Thresh19"), 4);
    assert_eq!(snap.item_name("DA_InfinityEdge"), "Infinity Edge");
    assert_eq!(snap.item_name("DA_Unknown_ThingName"), "ThingName");
}

#[test]
fn list_level_fields_are_derived_relative_to_the_snapshot() {
    let snap = snapshot();
    let by_id = |id: &str| snap.comps.iter().find(|c| c.id == id).unwrap();
    // pick rate = games / (total boards / 8): 192724 / (570743 / 8).
    assert!((by_id("430000").pick_rate - 192724. / (570743. / 8.)).abs() < 1e-6);
    // MetaTFT's rule: the comp named after a hero augment is situational (an emblem held on 40% of
    // boards is not enough, 50% is); it also gets the worst tier.
    let rare = by_id("430099");
    assert!(rare.situational && rare.tier == CompTier::C);
    assert!(snap.comps.iter().filter(|c| c.id != "430099").all(|c| !c.situational));
    assert_eq!(snap.comps[0].tier, CompTier::S);
    // Trend: last 3 days 4.10 vs earlier 4.30 -> improving; thin trend -> None.
    assert!((by_id("430000").trend.unwrap() + 0.2).abs() < 1e-9);
    assert!(by_id("430001").trend.unwrap() > 0.0);
    assert!(by_id("430053").trend.is_none() && rare.trend.is_none());
    // Difficulty is ranked within the snapshot: lowest score hard, highest easy.
    assert_eq!(by_id("430002").difficulty_level, Some(Difficulty::Hard));
    assert_eq!(by_id("430053").difficulty_level, Some(Difficulty::Easy));
    assert!(by_id("430000").difficulty_level.is_some());
    // 3★ units must be on the board.
    assert_eq!(by_id("430000").three_star, vec!["DA_Jhin19".to_string()]);
}

#[test]
fn component_priority_counts_recipe_parts_of_carry_items() {
    let mut snap = snapshot();
    let item = |recipe: &[&str]| tft_core::meta_snapshot::ItemInfo {
        name: String::new(),
        recipe: recipe.iter().map(|s| s.to_string()).collect(),
        desc: String::new(),
        kind: tft_core::meta_snapshot::ItemKind::Completed,
        ..Default::default()
    };
    snap.items.insert("DA_A".into(), item(&["DA_Component_X", "DA_Component_Y"]));
    snap.items.insert("DA_B".into(), item(&["DA_Component_X", "DA_Component_Z"]));
    snap.items.insert("DA_Component_Z".into(), tft_core::meta_snapshot::ItemInfo { name: "Z".into(), kind: tft_core::meta_snapshot::ItemKind::Component, ..Default::default() });
    snap.items.insert("DA_Artifact".into(), tft_core::meta_snapshot::ItemInfo { kind: tft_core::meta_snapshot::ItemKind::Artifact, ..Default::default() });
    let mut comp = snap.comps[0].clone();
    comp.carries = vec![tft_core::meta_snapshot::CarryBuild { unit: "DA_Jhin19".into(), items: vec!["DA_A".into(), "DA_B".into(), "DA_Component_Z".into(), "DA_Artifact".into()], avg_place: 3. }];
    let prio = snap.component_priority(&comp);
    assert_eq!(prio[0], ("DA_Component_X".to_string(), 2));
    assert_eq!(prio.iter().find(|(i, _)| i == "DA_Component_Z").unwrap().1, 2);
    assert_eq!(prio.iter().find(|(i, _)| i == "DA_Component_Y").unwrap().1, 1);
    assert_eq!(prio.len(), 3);
}

#[test]
fn gep_board_bench_and_own_items_only() {
    let mut acc = GepStateAccumulator::default();
    acc.apply(&json!({"info": {"me": {"summoner_name": "JacksAtPBE"}}}));
    acc.apply(&json!({"info": {"board": {"board_pieces":
        "{\"cell_1\":{\"name\":\"DA_Jhin19\",\"level\":\"2\",\"item_1\":\"DA_LastWhisper\",\"item_2\":\"\",\"item_3\":\"\"}}"}}}));
    acc.apply(&json!({"info": {"bench": {"bench_pieces":
        "{\"cell_2\":{\"name\":\"DA_Thresh19\",\"level\":\"1\",\"item_1\":\"\",\"item_2\":\"\",\"item_3\":\"\"}}"}}}));
    // Opponent data must never reach the player state.
    acc.apply(&json!({"info": {"board": {"opponent_board_pieces":
        "{\"cell_11\":{\"name\":\"DA_Vayne19\",\"level\":\"3\",\"item_1\":\"\",\"item_2\":\"\",\"item_3\":\"\"}}"}}}));
    acc.apply(&json!({"info": {"bench": {"item_bench": "[\
        {\"summoner\":\"Rammus\",\"bench_items\":[{\"name\":\"DA_Component_ChainVest\",\"count\":1}]},\
        {\"summoner\":\"JacksAtPBE\",\"bench_items\":[{\"name\":\"DA_Component_BFSword\",\"count\":1},\
            {\"name\":\"DA_Component_SparringGloves\",\"count\":1},{\"name\":\"DA_Consumable_ItemRemover\",\"count\":5}]}]"}}}));
    acc.apply(&json!({"info": {"match_info": {"round_type": "{\"stage\":\"3-2\",\"name\":\"Combat\",\"type\":\"PVP\"}"}}}));

    let state = acc.state();
    assert_eq!(state.units, vec![unit("DA_Jhin19", 2, &["DA_LastWhisper"]), unit("DA_Thresh19", 1, &[])]);
    assert_eq!(state.bench_items, vec!["DA_Component_BFSword".to_string(), "DA_Component_SparringGloves".to_string()]);
    assert_eq!(state.stage_major(), Some(3));

    // A new match clears the board but keeps who we are.
    acc.apply(&json!({"events": [{"name": "match_start", "data": ""}]}));
    assert!(acc.state().is_empty());
}

#[test]
fn suggests_the_comp_the_board_is_building() {
    let snap = snapshot();
    let state = PlayerState {
        units: vec![unit("DA_Jhin19", 2, &["DA_LastWhisper"]), unit("DA_Thresh19", 1, &[]), unit("DA_Lucian19", 1, &[])],
        bench_items: vec!["DA_Component_BFSword".into(), "DA_Component_SparringGloves".into()],
        level: Some(6),
        stage: Some("3-2".into()),
    };
    let top = suggest(&snap, &state, 3);
    assert_eq!(top.len(), 3);
    let first = &top[0];
    assert_eq!(snap.comps[first.comp_index].id, "430000");
    assert!(first.matched_units.contains(&"DA_Jhin19".to_string()));
    assert!(first.missing_units.contains(&"DA_Mel19".to_string()));

    let jhin = first.carry_items.iter().find(|c| c.unit == "DA_Jhin19").unwrap();
    let status = |id: &str| jhin.items.iter().find(|(i, _)| i == id).unwrap().1;
    assert_eq!(status("DA_LastWhisper"), ItemOwnership::Owned);
    assert_eq!(status("DA_InfinityEdge"), ItemOwnership::Craftable);
    assert_eq!(status("DA_Mosher19_Emblem"), ItemOwnership::Missing);
}

#[test]
fn empty_board_ranks_by_meta_strength() {
    let snap = snapshot();
    let top = suggest(&snap, &PlayerState::default(), 10);
    assert_eq!(top.len(), 5);
    assert_eq!(top[0].comp_index, 0, "strongest comp (sorted first in the snapshot) leads");
    assert!(top.windows(2).all(|w| w[0].score >= w[1].score));
}

#[test]
fn lookup_tolerates_null_fields() {
    // MetaTFT sends `"name": null` for a couple of units; that must not fail the whole refresh.
    let lookup: tft_core::metatft_raw_lookup::RawLookup = serde_json::from_str(
        r#"{"units":[{"apiName":"DA_Odd19","assetNames":["DA_Odd19"],"name":null,"cost":null}],"traits":null,"items":[]}"#,
    )
    .unwrap();
    let snap = build_snapshot(RawSources { lookup, ..Default::default() }, 0, StatsFilter::default());
    assert_eq!(snap.unit_name("DA_Odd19"), "Odd");
    assert_eq!(snap.unit_cost("DA_Odd19"), 1);
}

/// Hits the real MetaTFT endpoints: `cargo test -p tft-core -- --ignored`.
#[test]
#[ignore]
fn live_metatft_fetch_works() {
    let snap = tft_core::metatft_client::fetch_snapshot(StatsFilter::default(), false).unwrap();
    assert!(snap.comps.len() >= 10, "only {} comps", snap.comps.len());
    assert!(!snap.units.is_empty() && !snap.items.is_empty());
    assert!(!snap.unit_stats.is_empty() && !snap.item_stats.is_empty() && !snap.trait_stats.is_empty());
    assert!(!snap.augment_tiers.is_empty() && !snap.augments.is_empty());
    println!("patch {} · {} comps · {} units · {} items · {} traits · {} augment tiers · top: {}", snap.patch, snap.comps.len(), snap.unit_stats.len(), snap.item_stats.len(), snap.trait_stats.len(), snap.augment_tiers.len(), snap.comps[0].title);
}

#[test]
fn situational_follows_metatft_augment_and_emblem_rule() {
    use tft_core::meta_snapshot_builder::is_situational;
    use tft_core::metatft_raw_models::{RawCluster, RawTopItem};
    let snap = MetaSnapshot::default();
    let emblem = |pcnt: f64| RawCluster { top_items: vec![RawTopItem { item: "DA_Slayer19_Emblem".into(), pcnt }], ..Default::default() };
    assert!(is_situational(&snap, &emblem(0.5)));
    assert!(!is_situational(&snap, &emblem(0.49)));
    assert!(is_situational(&snap, &RawCluster { name_string: "DA_Sett19_HeroAugment".into(), ..Default::default() }));
    assert!(!is_situational(&snap, &RawCluster { name_string: "DA_Heartsteel19, DA_Sett19".into(), ..Default::default() }));
}
