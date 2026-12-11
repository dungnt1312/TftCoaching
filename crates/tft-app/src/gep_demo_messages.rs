//! "Thử với bàn cờ mẫu": GEP-shaped messages (same format the Overwolf bridge forwards) for a
//! believable mid-game board built from the current meta, so the live tab can be tried without
//! being in a match. Built from the data, so it keeps working after a patch.

use serde_json::{Value, json};
use tft_core::meta_snapshot::MetaSnapshot;

const DEMO_NAME: &str = "Demo";

fn pieces(units: &[(String, u8, Vec<String>)]) -> String {
    let cells: serde_json::Map<String, Value> = units
        .iter()
        .enumerate()
        .map(|(i, (name, star, items))| {
            let item = |n: usize| items.get(n).cloned().unwrap_or_default();
            (format!("cell_{}", i + 1), json!({"name": name, "level": star.to_string(), "item_1": item(0), "item_2": item(1), "item_3": item(2)}))
        })
        .collect();
    Value::Object(cells).to_string()
}

/// A stage 3-2 board: half of the 2nd-best comp's units (its first carry 2★ holding one of its
/// items) plus the components of another of that carry's items on the bench.
pub fn demo_messages(snapshot: &MetaSnapshot) -> Vec<Value> {
    let Some(comp) = snapshot.comps.get(1).or_else(|| snapshot.comps.first()) else { return Vec::new() };
    let carry = comp.carries.first();
    let mut board: Vec<(String, u8, Vec<String>)> = Vec::new();
    if let Some(carry) = carry {
        board.push((carry.unit.clone(), 2, carry.items.first().cloned().into_iter().collect()));
    }
    for unit in comp.units.iter().filter(|u| Some(*u) != carry.map(|c| &c.unit)).take(comp.units.len() / 2) {
        board.push((unit.clone(), 1, Vec::new()));
    }
    let bench_items: Vec<Value> = carry
        .and_then(|c| c.items.get(1))
        .and_then(|item| snapshot.items.get(item))
        .map(|info| info.recipe.iter().map(|c| json!({"name": c, "count": 1})).collect())
        .unwrap_or_default();

    vec![
        json!({"events": [{"name": "match_start", "data": ""}]}),
        json!({"info": {"me": {"summoner_name": DEMO_NAME, "xp": json!({"level": 6, "current_xp": 2, "xp_max": 36}).to_string()}}}),
        json!({"info": {"match_info": {"round_type": json!({"stage": "3-2", "name": "Combat", "type": "PVP"}).to_string()}}}),
        json!({"info": {"board": {"board_pieces": pieces(&board)}}}),
        json!({"info": {"bench": {"item_bench": json!([{"summoner": DEMO_NAME, "bench_items": bench_items}]).to_string()}}}),
    ]
}
