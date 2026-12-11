//! AI chat tool `get_entity_stats`: MetaTFT placement stats of champions, items or trait tiers
//! for the current rank/day filter — the best ones, or the ones the model names. Augments are
//! deliberately not a kind here (no augment win rates / placements, Riot policy).

use crate::llm_chat_tool_meta::{best_match, round2};
use crate::llm_chat_tool_registry::{ChatTool, ToolContext, string_list};
use crate::meta_snapshot::{CompStats, MetaSnapshot};
use anyhow::{Result, anyhow};
use serde_json::{Value, json};

const DEFAULT_LIMIT: usize = 10;
/// Top lists skip rarely played entries (tiny samples look best).
const MIN_PLAY_RATE: f64 = 0.01;

fn stat_row(name: String, stats: &CompStats, play_rate: f64) -> Value {
    json!({"name": name, "avg_place": round2(stats.avg_place), "top4_rate": round2(stats.top4), "win_rate": round2(stats.win), "play_rate": round2(play_rate), "games": stats.games.round()})
}

/// (id, display name, stats, play rate) rows of one kind, best average placement first.
fn rows(s: &MetaSnapshot, kind: &str) -> Result<Vec<(String, String, CompStats, f64)>> {
    Ok(match kind {
        "champion" => s.unit_stats.iter().map(|e| (e.id.clone(), s.unit_name(&e.id), e.stats, e.play_rate)).collect(),
        "item" => s.item_stats.iter().map(|e| (e.id.clone(), s.item_name(&e.id), e.stats, e.play_rate)).collect(),
        "trait" => s.trait_stats.iter().map(|e| (e.id.clone(), format!("{} (mốc {})", s.trait_name(&e.id), e.tier), e.stats, e.play_rate)).collect(),
        other => return Err(anyhow!("kind phải là champion, item hoặc trait (không phải {other})")),
    })
}

pub struct GetEntityStats;

impl ChatTool for GetEntityStats {
    fn name(&self) -> &'static str {
        "get_entity_stats"
    }
    fn description(&self) -> &'static str {
        "Thống kê MetaTFT (hạng TB, top 4, thắng, tỉ lệ chơi) của tướng / trang bị / tộc hệ theo mốc: top tốt nhất, hoặc theo tên. Không có cho lõi."
    }
    fn parameters(&self, _ctx: &ToolContext) -> Value {
        json!({"type": "object", "properties": {
            "kind": {"type": "string", "enum": ["champion", "item", "trait"]},
            "names": {"type": "array", "items": {"type": "string"}, "description": "Tên cần xem; bỏ trống = top tốt nhất"},
            "limit": {"type": "integer", "description": "Số dòng khi xem top, mặc định 10, tối đa 30"}},
            "required": ["kind"]})
    }
    fn label(&self, args: &Value) -> String {
        let names = string_list(args, "names");
        let kind = match args["kind"].as_str().unwrap_or("") {
            "champion" => "tướng",
            "item" => "trang bị",
            _ => "tộc hệ",
        };
        if names.is_empty() { format!("Xem thống kê {kind} mạnh nhất") } else { format!("Xem thống kê {kind}: {}", names.join(", ")) }
    }
    fn run(&self, ctx: &ToolContext, args: &Value) -> Result<Value> {
        let s = &ctx.snapshot;
        let all = rows(s, args["kind"].as_str().unwrap_or(""))?;
        let names = string_list(args, "names");
        let picked: Vec<Value> = if names.is_empty() {
            let limit = args["limit"].as_u64().map_or(DEFAULT_LIMIT, |n| n.clamp(1, 30) as usize);
            all.iter().filter(|r| r.3 >= MIN_PLAY_RATE).take(limit).map(|r| stat_row(r.1.clone(), &r.2, r.3)).collect()
        } else {
            names
                .iter()
                .map(|q| {
                    // Trait rows repeat per tier: every tier of the matched trait is returned.
                    match best_match(q, all.iter().map(|r| (r.0.as_str(), r.1.clone()))) {
                        Some((_, id)) => json!({"query": q, "rows": all.iter().filter(|r| r.0 == id).map(|r| stat_row(r.1.clone(), &r.2, r.3)).collect::<Vec<_>>()}),
                        None => json!({"query": q, "found": false}),
                    }
                })
                .collect()
        };
        Ok(json!({"patch": s.patch, "results": picked}))
    }
}
