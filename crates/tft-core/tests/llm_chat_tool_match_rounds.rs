//! AI tool `get_match_rounds`: the overview and the per-round view of a real (anonymized) recording.

use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;
use tft_core::llm_chat_tool_match_rounds::match_rounds_json;
use tft_core::llm_chat_tool_player::PlayerContext;
use tft_core::llm_chat_tool_registry::default_registry;
use tft_core::llm_chat_tools::ChatTools;
use tft_core::match_timeline_parsing::parse_match_timeline;
use tft_core::meta_snapshot::{MetaSnapshot, UnitInfo};

fn snapshot() -> MetaSnapshot {
    let units = HashMap::from([("DA_Vayne19".to_string(), UnitInfo { name: "Vayne".into(), ..Default::default() })]);
    MetaSnapshot { units, ..Default::default() }
}

/// Rounds 2-7 (monsters), 4-1, 4-2 and 5-2 of a game that ended 5th.
fn rounds(wanted: &[&str]) -> Value {
    let t = parse_match_timeline(include_str!("fixtures/match_timeline_rounds.json"), 5).unwrap();
    match_rounds_json(&snapshot(), &t, &wanted.iter().map(|w| w.to_string()).collect::<Vec<_>>())
}

#[test]
fn overview_has_one_line_per_round_and_no_boards_of_every_round() {
    let out = rounds(&[]);
    let lines: Vec<&str> = out["rounds"].as_array().unwrap().iter().map(|l| l.as_str().unwrap()).collect();
    assert_eq!(lines.len(), 4);
    assert!(lines[0].starts_with("2-7: đánh quái | máu "), "{}", lines[0]);
    assert!(lines[1].starts_with("4-1: thua ") && lines[1].contains("máu 42→31") && lines[1].contains("vàng 87 | cấp 7"), "{}", lines[1]);
    assert!(lines[2].ends_with("roll 12"), "{}", lines[2]);
    assert!(lines[3].contains("máu 7→0") && !lines[3].contains("vàng"), "gold of the last round is unknown: {}", lines[3]);
    // Last fight of each stage only.
    let boards: Vec<&str> = out["boards_by_stage"].as_array().unwrap().iter().map(|b| b["round"].as_str().unwrap()).collect();
    assert_eq!(boards, ["4-2", "5-2"]);
    assert!(out.get("round_details").is_none());
}

#[test]
fn asked_round_shows_both_boards_with_positions_and_damage() {
    let out = rounds(&["4-2", "9-9"]);
    let detail = &out["round_details"][0];
    let first = detail["board"][0].as_str().unwrap();
    assert!(first.starts_with("Vayne ") && first.contains('[') && first.ends_with("(hàng 1, cột 1)"), "{first}");
    assert!(!detail["opponent_board"].as_array().unwrap().is_empty());
    let damage = detail["damage"].as_array().unwrap();
    assert!((1..=5).contains(&damage.len()) && damage[0]["damage"].as_u64() > Some(0));
    assert_eq!(out["rounds_not_shown"], json!(["9-9"]));
    // Only unknown rounds: the overview lists the ones that exist.
    let out = rounds(&["9-9"]);
    assert!(out["rounds"].is_array() && out["rounds_not_shown"] == json!(["9-9"]));
}

#[test]
fn never_mentions_augments_or_win_chances_and_is_registered() {
    let text = format!("{}{}", rounds(&[]), rounds(&["4-1", "4-2", "5-2"])).to_lowercase();
    assert!(!text.contains("augment") && !text.contains("win_chance") && !text.contains("win_prob"));
    assert!(default_registry().names().contains(&"get_match_rounds"));
}

/// Manual check on a real match: `TFT_MATCH_ID`, `TFT_MATCH_PLAYER` (Tên#TAG), optional
/// `TFT_MATCH_ROUND`; needs the cached meta (`TFT_CACHE_DIR`).
#[test]
#[ignore = "calls MetaTFT"]
fn live_match_rounds() {
    let env = |k: &str| std::env::var(k).unwrap_or_default();
    let tools = ChatTools::new(Arc::new(tft_core::meta_cache_store::load_cached().expect("cached meta")), PlayerContext::default());
    let args = json!({ "match_id": env("TFT_MATCH_ID"), "player": env("TFT_MATCH_PLAYER") });
    let detail = tools.run("get_match_detail", &args).unwrap();
    println!("has_round_data {} | get_match_detail {} chars", detail["has_round_data"], detail.to_string().len());
    let overview = tools.run("get_match_rounds", &args).unwrap();
    println!("overview {} chars\n{overview:#}", overview.to_string().len());
    let round = env("TFT_MATCH_ROUND");
    if !round.is_empty() {
        let mut args = args;
        args["rounds"] = json!([round]);
        let out = tools.run("get_match_rounds", &args).unwrap();
        println!("round {} chars\n{out:#}", out.to_string().len());
    }
}
