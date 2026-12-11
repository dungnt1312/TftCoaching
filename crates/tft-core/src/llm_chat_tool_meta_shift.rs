//! AI chat tool `get_meta_shift`: what is moving in the meta — comps rising / falling within the
//! patch (`meta_shift_diff::comp_trends`) and, when the app kept the previous patch of this set,
//! comps / champions / items that got better or worse since then (`diff_snapshots`).

use crate::llm_chat_tool_meta::round2;
use crate::llm_chat_tool_registry::{ChatTool, ToolContext};
use crate::meta_shift_diff::{CompMove, EntityMove, comp_trends, diff_snapshots};
use crate::meta_snapshot::MetaSnapshot;
use crate::previous_patch_snapshot_store::load_previous_patch;
use anyhow::Result;
use serde_json::{Value, json};

const TOP: usize = 6;

fn comp_title(s: &MetaSnapshot, id: &str) -> String {
    s.comps.iter().find(|c| c.id == id).map_or_else(|| id.to_string(), |c| c.title.clone())
}

fn comp_move(s: &MetaSnapshot, m: &CompMove) -> Value {
    json!({"name": comp_title(s, &m.comp_id), "tier_now": m.tier_now.letter(), "tier_before": m.tier_before.letter(),
        "avg_place_now": round2(m.avg_place_now), "avg_place_change": round2(m.d_avg_place)})
}

fn entity_moves(moves: &[EntityMove], name: impl Fn(&str) -> String) -> Vec<Value> {
    moves.iter().take(TOP).map(|m| json!({"name": name(&m.id), "avg_place_now": round2(m.avg_place_now), "avg_place_change": round2(m.d_avg_place)})).collect()
}

pub struct GetMetaShift;

impl ChatTool for GetMetaShift {
    fn name(&self) -> &'static str {
        "get_meta_shift"
    }
    fn description(&self) -> &'static str {
        "Biến động meta: đội đang lên / xuống trong patch, và so với patch trước (đội, tướng, trang bị mạnh lên / yếu đi, đội mới / biến mất) nếu app còn giữ patch trước."
    }
    fn parameters(&self, _ctx: &ToolContext) -> Value {
        json!({"type": "object", "properties": {}})
    }
    fn label(&self, _args: &Value) -> String {
        "Xem biến động meta".into()
    }
    fn run(&self, ctx: &ToolContext, _args: &Value) -> Result<Value> {
        let s = &ctx.snapshot;
        let trends = comp_trends(s);
        let trend = |list: &[crate::meta_shift_diff::TrendEntry]| -> Vec<Value> {
            list.iter().take(TOP).map(|t| json!({"name": comp_title(s, &t.comp_id), "avg_place_change_recent_days": round2(t.trend)})).collect()
        };
        let mut out = json!({"patch": s.patch, "in_patch_rising": trend(&trends.rising), "in_patch_falling": trend(&trends.falling)});
        match load_previous_patch(s) {
            Some(previous) => {
                let d = diff_snapshots(s, &previous);
                out["vs_previous_patch"] = json!({
                    "previous_patch": previous.patch,
                    "comps_better": d.comps_up.iter().take(TOP).map(|m| comp_move(s, m)).collect::<Vec<_>>(),
                    "comps_worse": d.comps_down.iter().take(TOP).map(|m| comp_move(s, m)).collect::<Vec<_>>(),
                    "new_comps": d.new_comps.iter().take(TOP).map(|id| comp_title(s, id)).collect::<Vec<_>>(),
                    "gone_comps": d.gone_comps.iter().take(TOP).map(|g| g.title.clone()).collect::<Vec<_>>(),
                    "champions_better": entity_moves(&d.units.improved, |id| s.unit_name(id)),
                    "champions_worse": entity_moves(&d.units.worsened, |id| s.unit_name(id)),
                    "items_better": entity_moves(&d.items.improved, |id| s.item_name(id)),
                    "items_worse": entity_moves(&d.items.worsened, |id| s.item_name(id)),
                });
            }
            None => out["vs_previous_patch"] = json!("Chưa có dữ liệu patch trước (app chỉ giữ patch trước khi đã mở app ở patch đó)."),
        }
        Ok(out)
    }
}
