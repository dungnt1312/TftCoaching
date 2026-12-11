//! `explore_combination` without the network: model arguments → Explorer query, and the trimmed,
//! named result the model reads.

use serde_json::json;
use std::collections::HashMap;
use tft_core::llm_chat_tool_explorer::{query_from_args, result_json};
use tft_core::llm_chat_tool_registry::default_registry;
use tft_core::meta_snapshot::*;
use tft_core::metatft_explorer_builds_comps::{BuildRow, ExactCompRow};
use tft_core::metatft_explorer_result::{BreakdownRow, ExplorerResult, ExplorerStats};

fn snapshot() -> MetaSnapshot {
    let unit = |name: &str| UnitInfo { name: name.into(), cost: 4, ..Default::default() };
    let item = |name: &str| ItemInfo { name: name.into(), kind: ItemKind::Completed, ..Default::default() };
    MetaSnapshot {
        units: HashMap::from([("DA_Jhin19".into(), unit("Jhin")), ("DA_Illaoi19".into(), unit("Illaoi"))]),
        items: HashMap::from([("DA_InfinityEdge".into(), item("Vô Cực Kiếm")), ("DA_LastWhisper".into(), item("Cung Xanh"))]),
        traits: HashMap::from([("DA_Virtuosos19".into(), TraitInfo { name: "Classical".into(), breakpoints: vec![2, 4, 6], ..Default::default() })]),
        ..Default::default()
    }
}

#[test]
fn args_become_conditions_with_trait_unit_counts() {
    let s = snapshot();
    let args = json!({
        "champions": [{"name": "illaoi"}, {"name": "Jhin", "min_star": 2}],
        "items": [{"name": "vo cuc kiem", "on_champion": "Jhin"}, {"name": "Cung Xanh"}],
        "traits": [{"name": "Classical", "min_units": 4}],
        "level": 9
    });
    let (q, unknown) = query_from_args(&s, &args);
    assert!(unknown.is_empty(), "{unknown:?}");
    assert_eq!((q.units[0].id.as_str(), q.units[0].min_star), ("DA_Illaoi19", 1));
    assert_eq!((q.units[1].id.as_str(), q.units[1].min_star), ("DA_Jhin19", 2));
    assert_eq!(q.items[0].on_unit.as_deref(), Some("DA_Jhin19"));
    assert_eq!(q.items[1].on_unit, None);
    // 4 units = 2nd breakpoint, "or more" = up to the last one.
    assert_eq!((q.traits[0].min_tier, q.traits[0].max_tier), (2, 3));
    assert_eq!(q.level, Some(9));
    // No count = first breakpoint.
    let (q, _) = query_from_args(&s, &json!({"traits": [{"name": "Classical"}]}));
    assert_eq!((q.traits[0].min_tier, q.traits[0].max_tier), (1, 3));
}

#[test]
fn unknown_names_are_reported() {
    let (q, unknown) = query_from_args(&snapshot(), &json!({"champions": [{"name": "Zzzzq"}], "items": [{"name": "Cung Xanh", "on_champion": "Qqqqz"}]}));
    assert!(q.is_empty());
    assert_eq!(unknown, ["Zzzzq", "Qqqqz"]);
}

#[test]
fn result_is_named_and_trimmed() {
    let s = snapshot();
    let stats = ExplorerStats::from_counts(&[10, 10, 10, 10, 10, 10, 10, 10]);
    let row = |id: &str, tier| BreakdownRow { id: id.into(), tier, stats };
    let result = ExplorerResult {
        stats,
        units: (0..20).map(|_| row("DA_Jhin19", 0)).collect(),
        items: vec![row("DA_InfinityEdge", 0)],
        items_on: Some("DA_Illaoi19".into()),
        traits: vec![row("DA_Virtuosos19", 2)],
        builds: vec![BuildRow { items: vec!["DA_InfinityEdge".into(), "DA_LastWhisper".into()], stats }],
        exact_comps: vec![ExactCompRow { units: vec!["DA_Illaoi19".into(), "DA_Jhin19".into()], traits: vec![("DA_Virtuosos19".into(), 3)], stats }],
        comp_size: 9,
        ..Default::default()
    };
    let v = result_json(&s, &result);
    assert_eq!(v["overall"]["games"], 80);
    assert_eq!(v["overall"]["avg_place"], 4.5);
    assert_eq!(v["best_champions_to_add"].as_array().unwrap().len(), 8);
    assert_eq!(v["best_champions_to_add"][0]["name"], "Jhin");
    assert_eq!(v["items"]["on_champion"], "Illaoi");
    assert_eq!(v["best_traits_to_add"][0]["name"], "Classical 4");
    assert_eq!(v["item_sets_most_played"][0]["items"], json!(["Vô Cực Kiếm", "Cung Xanh"]));
    assert_eq!(v["exact_boards_most_played"]["board_size"], 9);
    assert_eq!(v["exact_boards_most_played"]["rows"][0]["traits"], json!(["Classical 6"]));
}

#[test]
fn tool_is_registered() {
    assert!(default_registry().names().contains(&"explore_combination"));
}

#[test]
#[ignore = "calls MetaTFT through the HTTP cache"]
fn live_explore_combination() {
    use std::sync::Arc;
    use tft_core::llm_chat_tool_player::PlayerContext;
    use tft_core::llm_chat_tool_registry::ToolContext;
    let snapshot = tft_core::meta_cache_store::load_cached().expect("open the app once to cache the meta");
    let ctx = ToolContext { snapshot: Arc::new(snapshot), player: PlayerContext { owner_riot_id: String::new(), region: "VN2".into() } };
    let args: serde_json::Value = serde_json::from_str(&std::env::var("TFT_EXPLORE_ARGS").unwrap_or_else(|_| r#"{"champions":[{"name":"Illaoi"}]}"#.into())).unwrap();
    let out = default_registry().run(&ctx, "explore_combination", &args).unwrap();
    assert!(out["overall"]["games"].as_u64().unwrap() > 0);
    println!("{}", serde_json::to_string_pretty(&out).unwrap());
}

#[test]
fn duplicate_items_become_copies_and_holders_become_champions() {
    let s = snapshot();
    let args = json!({"items": [{"name": "Vô Cực Kiếm", "on_champion": "Jhin"}, {"name": "Vô Cực Kiếm", "on_champion": "Jhin"}, {"name": " "}]});
    let (q, unknown) = query_from_args(&s, &args);
    assert!(unknown.is_empty(), "blank names are skipped: {unknown:?}");
    assert_eq!(q.units[0].id, "DA_Jhin19", "the holder is a condition (item sets need it)");
    assert_eq!((q.items.len(), q.items[0].count), (1, 2));
    assert!(q.params().contains("unit_item_unique=DA_Jhin19-1%26DA_InfinityEdge-2"));
    let echo = tft_core::llm_chat_tool_explorer::query_json(&s, &q);
    assert_eq!(echo["items"][0]["copies"], 2);
    assert_eq!(echo["items"][0]["on_champion"], "Jhin");
}
