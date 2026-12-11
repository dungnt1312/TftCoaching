//! AI chat tools over the current meta snapshot: comps for starting components, the comp tier
//! list and one comp's details. Names in and out are the app's localized names; the model may
//! also pass English names (matched against the raw ids). Comp stats only; recommended augments are MetaTFT's pro tier list (tier only, no augment win rates).

use crate::comp_augments::{CompAugment, FEATURED_TIER};
use crate::comp_details::fetch_comp_details;
use crate::llm_chat_tool_registry::{ChatTool, ToolContext, string_list};
use crate::meta_snapshot::{ItemKind, MetaComp, MetaSnapshot, pretty_id};
use crate::starting_components_finder::{craftable_from, find_comps};
use crate::text_search::{SearchKey, normalize};
use anyhow::{Result, anyhow};
use serde_json::{Value, json};

pub(crate) const COMPS_FOR_COMPONENTS_LIMIT: usize = 6;
pub(crate) const META_LIST_DEFAULT: usize = 12;

pub(crate) fn round2(x: f64) -> f64 {
    (x * 100.).round() / 100.
}

/// Best candidate id for a free-text name: exact (accent-insensitive) name first, then the best
/// word match over the name and the raw id ("BF Sword" finds `TFT_Item_BFSword`).
pub(crate) fn resolve<'a>(query: &str, candidates: impl Iterator<Item = (&'a str, String)>) -> Option<&'a str> {
    best_match(query, candidates).map(|(_, id)| id)
}

/// `resolve` with the match score (100 = exact name), to compare matches across kinds.
pub(crate) fn best_match<'a>(query: &str, candidates: impl Iterator<Item = (&'a str, String)>) -> Option<(u32, &'a str)> {
    let q = normalize(query);
    if q.is_empty() {
        return None;
    }
    let mut best: Option<(u32, usize, &'a str)> = None;
    for (id, name) in candidates {
        let score = if normalize(&name) == q { 100 } else { SearchKey::new([name.as_str(), pretty_id(id).as_str(), id]).score(&q) };
        if score == 0 {
            continue;
        }
        let better = best.is_none_or(|(s, len, _)| score > s || (score == s && name.len() < len));
        if better {
            best = Some((score, name.len(), id));
        }
    }
    best.map(|(score, _, id)| (score, id))
}

fn names(s: &MetaSnapshot, ids: &[String]) -> Vec<String> {
    ids.iter().map(|i| s.item_name(i)).collect()
}

/// One comp as the model sees it in lists.
pub(crate) fn comp_summary(s: &MetaSnapshot, comp: &MetaComp) -> Value {
    json!({
        "name": comp.title,
        "tier": comp.tier.letter(),
        "avg_place": round2(comp.stats.avg_place),
        "top4_rate": round2(comp.stats.top4),
        "win_rate": round2(comp.stats.win),
        "picks_per_lobby": round2(comp.pick_rate),
        "difficulty": comp.difficulty_level.map(|d| d.label()),
        "situational": comp.situational,
        "carries": comp.carries.iter().map(|c| json!({"unit": s.unit_name(&c.unit), "items": names(s, &c.items)})).collect::<Vec<_>>(),
        "levelling": comp.levelling,
    })
}


pub struct FindCompsForComponents;

impl ChatTool for FindCompsForComponents {
    fn name(&self) -> &'static str {
        "find_comps_for_components"
    }
    fn description(&self) -> &'static str {
        "Xếp hạng đội hình meta hợp nhất với các mảnh đồ (thành phần) đang có, kèm đồ ghép được cho carry. Dùng cho câu hỏi đồ khởi đầu."
    }
    fn parameters(&self, ctx: &ToolContext) -> Value {
        let s = &ctx.snapshot;
        let components: Vec<String> = s.items_of_kind(ItemKind::Component).iter().map(|id| s.item_name(id)).collect();
        json!({"type": "object", "properties": {"components": {"type": "array", "items": {"type": "string", "enum": components},
            "description": "Mảnh đồ đang có, lặp lại nếu có 2 mảnh giống nhau"}}, "required": ["components"]})
    }
    fn label(&self, args: &Value) -> String {
        format!("Tìm đội hình cho: {}", string_list(args, "components").join(", "))
    }
    fn run(&self, ctx: &ToolContext, args: &Value) -> Result<Value> {
        let s = &ctx.snapshot;
        let components = s.items_of_kind(ItemKind::Component);
        let mut held = Vec::new();
        let mut unknown = Vec::new();
        for name in string_list(args, "components") {
            match resolve(&name, components.iter().map(|id| (*id, s.item_name(id)))) {
                Some(id) => held.push(id.to_string()),
                None => unknown.push(name),
            }
        }
        if held.is_empty() {
            return Err(anyhow!("Không nhận ra mảnh đồ nào. Mảnh đồ hợp lệ: {}", components.iter().map(|id| s.item_name(id)).collect::<Vec<_>>().join(", ")));
        }
        let matches: Vec<Value> = find_comps(s, &held)
            .into_iter()
            .take(COMPS_FOR_COMPONENTS_LIMIT)
            .map(|m| {
                let mut v = comp_summary(s, &s.comps[m.comp_index]);
                v["fit_percent"] = json!((m.fit * 100.).round());
                v["uses_components"] = json!(m.used.iter().map(|(id, n)| format!("{} x{n}", s.item_name(id))).collect::<Vec<_>>());
                v["craftable_for_carries"] =
                    json!(m.pairs.iter().map(|p| format!("{} → {}", s.item_name(&p.item), s.unit_name(&p.unit))).collect::<Vec<_>>());
                v
            })
            .collect();
        Ok(json!({
            "held_components": names(s, &held),
            "not_recognized": unknown,
            "craftable_items": names(s, &craftable_from(s, &held)),
            "comps_ranked_by_fit_and_strength": matches,
        }))
    }
}

pub struct ListMetaComps;

impl ChatTool for ListMetaComps {
    fn name(&self) -> &'static str {
        "list_meta_comps"
    }
    fn description(&self) -> &'static str {
        "Bảng xếp hạng đội hình meta hiện tại (tốt nhất trước): tier, hạng TB, top 4, carry + đồ, cách lên cấp."
    }
    fn parameters(&self, _ctx: &ToolContext) -> Value {
        json!({"type": "object", "properties": {"limit": {"type": "integer", "description": "Số đội, mặc định 12, tối đa 40"},
            "include_situational": {"type": "boolean", "description": "Gồm cả đội ít người chơi"}}})
    }
    fn label(&self, _args: &Value) -> String {
        "Xem bảng xếp hạng đội hình".into()
    }
    fn run(&self, ctx: &ToolContext, args: &Value) -> Result<Value> {
        let s = &ctx.snapshot;
        let limit = args["limit"].as_u64().map_or(META_LIST_DEFAULT, |n| n.clamp(1, 40) as usize);
        let situational = args["include_situational"].as_bool().unwrap_or(false);
        let comps: Vec<Value> = s.comps.iter().filter(|c| situational || !c.situational).take(limit).map(|c| comp_summary(s, c)).collect();
        Ok(json!({"set": s.set_name, "patch": s.patch, "comps_best_first": comps}))
    }
}

/// `[{name, tier}]` with the localized augment name; featured augments get tier "core".
pub(crate) fn recommended_augments_json(s: &MetaSnapshot, augments: &[CompAugment]) -> Value {
    json!(augments
        .iter()
        .map(|a| json!({"name": s.augment_name(&a.id), "tier": if a.tier == FEATURED_TIER { "core" } else { a.tier.as_str() }}))
        .collect::<Vec<_>>())
}

pub struct GetCompDetails;

impl ChatTool for GetCompDetails {
    fn name(&self) -> &'static str {
        "get_comp_details"
    }
    fn description(&self) -> &'static str {
        "Chi tiết một đội hình meta: tướng (giá, 3 sao), tộc hệ, build carry, ưu tiên mảnh đồ, xu hướng, lõi khuyên dùng (bậc S-D do pro MetaTFT xếp)."
    }
    fn parameters(&self, _ctx: &ToolContext) -> Value {
        json!({"type": "object", "properties": {"name": {"type": "string", "description": "Tên đội hình hoặc tên carry, VD 'Cổ Điển Jhin'"}}, "required": ["name"]})
    }
    fn label(&self, args: &Value) -> String {
        format!("Xem đội hình {}", args["name"].as_str().unwrap_or(""))
    }
    fn run(&self, ctx: &ToolContext, args: &Value) -> Result<Value> {
        let s = &ctx.snapshot;
        let query = args["name"].as_str().unwrap_or("");
        let id = resolve(query, s.comps.iter().map(|c| (c.id.as_str(), c.title.clone()))).ok_or_else(|| anyhow!("Không tìm thấy đội hình \"{query}\""))?;
        let comp = s.comps.iter().find(|c| c.id == id).ok_or_else(|| anyhow!("Không tìm thấy đội hình"))?;
        let mut v = comp_summary(s, comp);
        v["units"] = json!(comp
            .units
            .iter()
            .map(|u| json!({"name": s.unit_name(u), "cost": s.unit_cost(u), "three_star": comp.three_star.contains(u)}))
            .collect::<Vec<_>>());
        v["traits"] = json!(comp.traits.iter().map(|(t, n)| format!("{} {n}", s.trait_name(t))).collect::<Vec<_>>());
        v["carry_builds"] =
            json!(comp.carries.iter().map(|c| json!({"unit": s.unit_name(&c.unit), "items": names(s, &c.items), "avg_place": round2(c.avg_place)})).collect::<Vec<_>>());
        v["component_priority"] = json!(s.component_priority(comp).iter().map(|(id, n)| format!("{} x{n}", s.item_name(id))).collect::<Vec<_>>());
        v["trend_avg_place_change"] = json!(comp.trend.map(round2));
        // Best effort (cached 3 h): without detail data the rest of the answer is still useful.
        if let Ok(details) = fetch_comp_details(&comp.id) {
            if !details.augments.is_empty() {
                v["recommended_augments"] = recommended_augments_json(s, &details.augments);
                v["recommended_augments_note"] = json!("Bậc S-D do pro trên MetaTFT xếp (S tốt nhất), 'core' = lõi đội hình xây quanh. MetaTFT không công bố hạng TB / tỉ lệ thắng của lõi theo đội hình.");
            }
        }
        Ok(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recommended_augments_use_names_and_core_marker() {
        let mut s = MetaSnapshot::default();
        s.augments.insert("DA_A".into(), crate::meta_snapshot::AugmentInfo { name: "Giàu Sụ".into(), ..Default::default() });
        let list = vec![CompAugment { id: "DA_A".into(), tier: "★".into() }, CompAugment { id: "DA_B_Thing".into(), tier: "S".into() }];
        let v = recommended_augments_json(&s, &list);
        assert_eq!(v[0], json!({"name": "Giàu Sụ", "tier": "core"}));
        assert_eq!(v[1]["tier"], "S");
    }
}
