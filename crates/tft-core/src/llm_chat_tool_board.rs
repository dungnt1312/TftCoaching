//! AI chat tool `suggest_comps_for_board`: the owner describes (or the model reads off a
//! screenshot) the units, stars and items they have → the closest meta comps (`comp_suggester`,
//! same scoring as the live page), what is still missing, how their items fit the carries, and
//! which traits the board has active now.

use crate::comp_suggester::suggest;
use crate::gep_player_state::{OwnedUnit, PlayerState};
use crate::llm_chat_tool_meta::{best_match, comp_summary, round2};
use crate::llm_chat_tool_registry::{ChatTool, ToolContext, string_list};
use crate::meta_snapshot::MetaSnapshot;
use crate::team_builder::active_traits;
use anyhow::{Result, anyhow};
use serde_json::{Value, json};

const SUGGESTIONS: usize = 5;
const MAX_UNITS: usize = 15;

pub(crate) fn unit_id(s: &MetaSnapshot, name: &str) -> Option<String> {
    best_match(name, s.units.iter().filter(|(_, u)| !u.traits.is_empty()).map(|(id, u)| (id.as_str(), u.name.clone()))).map(|(_, id)| id.to_string())
}

/// Item ids for `names`; names that match nothing go to `unknown`.
pub(crate) fn item_ids(s: &MetaSnapshot, names: Vec<String>, unknown: &mut Vec<String>) -> Vec<String> {
    let mut ids = Vec::new();
    for name in names {
        match best_match(&name, s.items.iter().map(|(id, i)| (id.as_str(), i.name.clone()))) {
            Some((_, id)) => ids.push(id.to_string()),
            None => unknown.push(name),
        }
    }
    ids
}

pub struct SuggestCompsForBoard;

impl ChatTool for SuggestCompsForBoard {
    fn name(&self) -> &'static str {
        "suggest_comps_for_board"
    }
    fn description(&self) -> &'static str {
        "Gợi ý đội hình meta gần nhất với bàn cờ hiện có (tướng, sao, đồ trên tướng, đồ trên ghế, vòng đấu): thiếu tướng nào, đồ hợp carry nào, tộc hệ đang kích hoạt. Dùng khi anh mô tả hoặc gửi ảnh bàn cờ."
    }
    fn parameters(&self, _ctx: &ToolContext) -> Value {
        json!({"type": "object", "properties": {
            "units": {"type": "array", "items": {"type": "object", "properties": {
                "name": {"type": "string"}, "star": {"type": "integer", "description": "1-3, mặc định 1"},
                "items": {"type": "array", "items": {"type": "string"}}}, "required": ["name"]},
                "description": "Tướng trên bàn và trên ghế"},
            "bench_items": {"type": "array", "items": {"type": "string"}, "description": "Đồ / mảnh đồ chưa lắp"},
            "stage": {"type": "string", "description": "Vòng đấu, VD \"3-2\""},
            "level": {"type": "integer"}},
            "required": ["units"]})
    }
    fn label(&self, args: &Value) -> String {
        let units: Vec<&str> = args["units"].as_array().map(|a| a.iter().filter_map(|u| u["name"].as_str()).collect()).unwrap_or_default();
        format!("Gợi ý đội hình cho bàn: {}", units.join(", "))
    }
    fn run(&self, ctx: &ToolContext, args: &Value) -> Result<Value> {
        let s = &ctx.snapshot;
        let mut unknown: Vec<String> = Vec::new();
        let mut units = Vec::new();
        for u in args["units"].as_array().into_iter().flatten().take(MAX_UNITS) {
            let name = u["name"].as_str().unwrap_or("");
            let Some(id) = unit_id(s, name) else {
                unknown.push(name.to_string());
                continue;
            };
            let items = item_ids(s, string_list(u, "items"), &mut unknown);
            units.push(OwnedUnit { name: id, star: u["star"].as_u64().unwrap_or(1).clamp(1, 3) as u8, items });
        }
        if units.is_empty() {
            return Err(anyhow!("Không nhận ra tướng nào trên bàn: {}", unknown.join(", ")));
        }
        let bench_items = item_ids(s, string_list(args, "bench_items"), &mut unknown);
        let state = PlayerState { units, bench_items, level: args["level"].as_u64().map(|l| l as u8), stage: args["stage"].as_str().map(str::to_string) };
        let ids: Vec<String> = state.units.iter().map(|u| u.name.clone()).collect();
        let traits: Vec<String> = active_traits(s, &ids).iter().filter(|t| t.tier > 0).map(|t| format!("{} {}", s.trait_name(&t.id), t.count)).collect();
        let comps: Vec<Value> = suggest(s, &state, SUGGESTIONS)
            .into_iter()
            .map(|g| {
                let mut v = comp_summary(s, &s.comps[g.comp_index]);
                v["match_score"] = json!(round2(g.score as f64));
                v["have_units"] = json!(g.matched_units.iter().map(|u| s.unit_name(u)).collect::<Vec<_>>());
                v["missing_units"] = json!(g.missing_units.iter().map(|u| s.unit_name(u)).collect::<Vec<_>>());
                v["item_plan"] = json!(g
                    .carry_items
                    .iter()
                    .map(|c| json!({"carry": s.unit_name(&c.unit), "items": c.items.iter().map(|(i, own)| json!({"item": s.item_name(i), "status": own})).collect::<Vec<_>>()}))
                    .collect::<Vec<_>>());
                v
            })
            .collect();
        Ok(json!({"active_traits": traits, "not_recognized": unknown, "closest_comps": comps}))
    }
}
