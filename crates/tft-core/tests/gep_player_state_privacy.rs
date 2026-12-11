//! Own-data-only rules of the GEP accumulator: other players' item benches are never kept,
//! same game name with another tag is not "us", and boards seen while spectating are ignored.

use serde_json::json;
use tft_core::gep_player_state::GepStateAccumulator;

fn item_bench(entries: serde_json::Value) -> serde_json::Value {
    json!({"info": {"bench": {"item_bench": entries.to_string()}}})
}

fn board(unit: &str) -> serde_json::Value {
    json!({"info": {"board": {"board_pieces": json!({"cell_1": {"name": unit, "level": "1", "item_1": "", "item_2": "", "item_3": ""}}).to_string()}}})
}

#[test]
fn item_bench_before_name_is_dropped_not_kept() {
    let mut acc = GepStateAccumulator::default();
    acc.apply(&item_bench(json!([{"summoner": "Me", "bench_items": [{"name": "DA_Component_BFSword", "count": 1}]}])));
    acc.apply(&json!({"info": {"me": {"summoner_name": "Me"}}}));
    // The earlier update was not retained: nothing shows until the next item_bench.
    assert!(acc.state().bench_items.is_empty());
    acc.apply(&item_bench(json!([{"summoner": "Me", "bench_items": [{"name": "DA_Component_BFSword", "count": 2}]}])));
    assert_eq!(acc.state().bench_items, vec!["DA_Component_BFSword", "DA_Component_BFSword"]);
}

#[test]
fn same_game_name_other_tag_is_not_us() {
    let mut acc = GepStateAccumulator::default();
    acc.apply(&json!({"info": {"summoner_info": {"player_info": "{\"gameName\":\"Me\",\"tagLine\":\"VN2\"}"}}}));
    acc.apply(&item_bench(json!([
        {"summoner": "Me", "tag_line": "KR1", "bench_items": [{"name": "DA_Component_Spatula", "count": 1}]},
        {"summoner": "Me", "tag_line": "VN2", "bench_items": [{"name": "DA_Component_ChainVest", "count": 1}]}
    ])));
    assert_eq!(acc.state().bench_items, vec!["DA_Component_ChainVest"]);
}

#[test]
fn boards_while_spectating_someone_else_are_ignored() {
    let mut acc = GepStateAccumulator::default();
    acc.apply(&json!({"info": {"me": {"summoner_name": "Me"}}}));
    acc.apply(&board("DA_Jhin19"));
    acc.apply(&json!({"info": {"match_info": {"board_spectate": "Rival#1111"}}}));
    acc.apply(&board("DA_Vayne19"));
    assert_eq!(acc.state().units[0].name, "DA_Jhin19");
    // Back on our own board: updates count again.
    acc.apply(&json!({"info": {"match_info": {"board_spectate": "Me#VN2"}}}));
    acc.apply(&board("DA_Thresh19"));
    assert_eq!(acc.state().units[0].name, "DA_Thresh19");
}

#[test]
fn remembered_names_are_capped() {
    let mut acc = GepStateAccumulator::default();
    for i in 0..50 {
        acc.apply(&json!({"info": {"me": {"summoner_name": format!("Spoof{i}")}}}));
    }
    // A spoofed 10th name must not be accepted as "us".
    acc.apply(&item_bench(json!([{"summoner": "Spoof10", "bench_items": [{"name": "DA_Component_Spatula", "count": 1}]}])));
    assert!(acc.state().bench_items.is_empty());
}
