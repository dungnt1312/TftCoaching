//! AI chat tool `explore_combination`: the "Khám phá" page for the model. Any AND-combination of
//! champions (min star), items (optionally on a champion), trait unit counts and player level →
//! MetaTFT Explorer stats over the current rank/day filter: headline numbers, best champions /
//! items / traits to add, item sets of the first champion, exact boards (off-meta comps
//! included) and the meta comps the sample boards fall into. Same fetch + cache as the page.

use crate::llm_chat_tool_meta::{resolve, round2};
use crate::llm_chat_tool_registry::{ChatTool, ToolContext};
use crate::meta_snapshot::MetaSnapshot;
use crate::metatft_explorer_builds_comps::{COMP_SIZES, DEFAULT_COMP_SIZE};
use crate::metatft_explorer_client::{ExplorerOptions, fetch_explorer};
use crate::metatft_explorer_splits::SplitKind;
use crate::metatft_explorer_query::ExplorerQuery;
use crate::metatft_explorer_result::{ExplorerResult, ExplorerStats, comps_of_boards, noise_floor};
use anyhow::{Result, bail};
use serde_json::{Value, json};

/// Rows per table sent to the model (keeps the tool result small).
const ROWS: usize = 8;

fn stats_json(s: &ExplorerStats) -> Value {
    json!({"avg_place": round2(s.avg_place), "top4_rate": round2(s.top4), "win_rate": round2(s.win), "games": s.games})
}

fn with_stats(mut row: Value, s: &ExplorerStats) -> Value {
    if let (Some(obj), Value::Object(stats)) = (row.as_object_mut(), stats_json(s)) {
        obj.extend(stats);
    }
    row
}

/// Trait label with its unit count: "Classical 4".
fn trait_label(s: &MetaSnapshot, id: &str, tier: u8) -> String {
    let units = s.traits.get(id).and_then(|t| t.breakpoints.get(tier.saturating_sub(1) as usize)).copied();
    format!("{} {}", s.trait_name(id), units.map_or_else(|| format!("mốc {tier}"), |n| n.to_string()))
}

/// Model arguments → query. Unknown names are collected so the model can retry / ask.
pub fn query_from_args(s: &MetaSnapshot, args: &Value) -> (ExplorerQuery, Vec<String>) {
    let mut query = ExplorerQuery::default();
    let mut unknown = Vec::new();
    let unit_id = |name: &str| resolve(name, s.units.iter().map(|(id, u)| (id.as_str(), u.name.clone()))).map(str::to_string);
    let list = |key: &str| args[key].as_array().cloned().unwrap_or_default();
    let name_of = |v: &Value| v["name"].as_str().or(v.as_str()).map(str::trim).unwrap_or("").to_string();
    for u in list("champions") {
        let name = name_of(&u);
        if name.is_empty() {
            continue;
        }
        match unit_id(&name) {
            Some(id) => query.set_unit(&id, u["min_star"].as_u64().unwrap_or(1).min(3) as u8),
            None => unknown.push(name),
        }
    }
    // (item, holder) → copies: listing a item twice (or `count` 2) = at least 2 copies.
    let mut wanted: Vec<(String, Option<String>, u8)> = Vec::new();
    for i in list("items") {
        let name = name_of(&i);
        if name.is_empty() {
            continue;
        }
        let on = i["on_champion"].as_str().map(str::trim).filter(|n| !n.is_empty());
        let on_id = on.and_then(unit_id);
        let item = resolve(&name, s.items.iter().map(|(id, it)| (id.as_str(), it.name.clone())));
        match (item, on, on_id) {
            (Some(item), on, on_id) if on.is_none() || on_id.is_some() => {
                let copies = i["count"].as_u64().unwrap_or(1).clamp(1, 3) as u8;
                match wanted.iter_mut().find(|w| w.0 == item && w.1 == on_id) {
                    Some(w) => w.2 += copies,
                    None => wanted.push((item.to_string(), on_id, copies)),
                }
            }
            (Some(_), Some(on), _) => unknown.push(on.to_string()),
            _ => unknown.push(name),
        }
    }
    for (item, on, copies) in &wanted {
        // A holder is a condition too (and gets the item sets when it is the first champion).
        if let Some(unit) = on.as_deref().filter(|u| !query.has_unit(u)) {
            query.set_unit(unit, 1);
        }
        query.set_item_copies(item, on.as_deref(), *copies);
    }
    for t in list("traits") {
        let name = name_of(&t);
        if name.is_empty() {
            continue;
        }
        let Some(id) = resolve(&name, s.traits.keys().map(|id| (id.as_str(), s.trait_name(id)))) else {
            unknown.push(name);
            continue;
        };
        // "at least N units" → the highest breakpoint reached with N units and every tier above.
        let breakpoints = s.traits.get(id).map(|t| t.breakpoints.clone()).unwrap_or_default();
        let count = t["min_units"].as_u64().unwrap_or(0) as u32;
        let min_tier = breakpoints.iter().filter(|b| **b <= count).count().max(1) as u8;
        query.set_trait(id, min_tier, (breakpoints.len() as u8).max(min_tier));
    }
    query.level = args["level"].as_u64().filter(|l| (1..=11).contains(l)).map(|l| l as u8);
    (query, unknown)
}

/// The conditions as understood (display names), so the model can catch a wrong name match.
pub fn query_json(s: &MetaSnapshot, q: &ExplorerQuery) -> Value {
    json!({
        "champions": q.units.iter().map(|u| json!({"name": s.unit_name(&u.id), "min_star": u.min_star})).collect::<Vec<_>>(),
        "items": q.items.iter().map(|i| json!({"name": s.item_name(&i.item), "copies": i.count, "on_champion": i.on_unit.as_deref().map(|u| s.unit_name(u))})).collect::<Vec<_>>(),
        "traits": q.traits.iter().map(|t| format!("{}+", trait_label(s, &t.id, t.min_tier))).collect::<Vec<_>>(),
        "level": q.level,
    })
}

/// The picked split: spare trait units (+1 / +2), or per server / rank with popularity
/// (1.0 = as common there as overall).
fn split_json(s: &MetaSnapshot, result: &ExplorerResult) -> Value {
    let rows: Vec<Value> = result
        .splits
        .iter()
        .filter(|r| result.split != SplitKind::ExtraTraits || r.stats.games >= result.stats.games / 1000)
        .take(if result.split == SplitKind::ExtraTraits { ROWS } else { 16 })
        .map(|r| {
            let name = match (result.split, &r.key) {
                (SplitKind::ExtraTraits, Some(id)) => format!("+{} {}", r.extra, s.trait_name(id)),
                (SplitKind::ExtraTraits, None) => "không dư tướng tộc nào".to_string(),
                (SplitKind::Level, key) => format!("cấp {}", key.as_deref().unwrap_or("?")),
                (_, key) => key.clone().unwrap_or_default(),
            };
            let mut row = with_stats(json!({"name": name, "share": round2(r.share)}), &r.stats);
            if let Some(p) = r.popularity {
                row["popularity"] = json!(round2(p));
            }
            row
        })
        .collect();
    let mut out = json!({"kind": result.split.endpoint(), "rows": rows});
    if result.split == SplitKind::Level {
        // Unlike `overall`, these rows are not limited to the query's level.
        out["ignores_level_condition"] = json!(true);
    }
    if result.split == SplitKind::Rank {
        // Unlike `overall`, these rows are not limited to the rank filter.
        out["all_ranks"] = json!(true);
        out["avg_place_all_ranks"] = json!(crate::metatft_explorer_splits::rows_avg_place(&result.splits).map(round2));
    }
    out
}

/// The page's result, trimmed and named for the model.
pub fn result_json(s: &MetaSnapshot, result: &ExplorerResult) -> Value {
    // Rows are best placement first: without a floor, rare flukes would fill the list.
    let floor = noise_floor(result.stats.games);
    let named = |rows: &[crate::metatft_explorer_result::BreakdownRow], name: &dyn Fn(&str, u8) -> String| -> Vec<Value> {
        rows.iter().filter(|r| r.stats.games >= floor).take(ROWS).map(|r| with_stats(json!({"name": name(&r.id, r.tier)}), &r.stats)).collect()
    };
    // Item sets and exact boards split the games thinly: keep 0.1% of them.
    let thin_floor = (result.stats.games / 1000).max(20);
    let builds: Vec<Value> = result.builds.iter().filter(|b| b.stats.games >= thin_floor).take(ROWS).map(|b| with_stats(json!({"items": b.items.iter().map(|i| s.item_name(i)).collect::<Vec<_>>()}), &b.stats)).collect();
    let exact: Vec<Value> = result
        .exact_comps
        .iter()
        .filter(|c| c.stats.games >= thin_floor)
        .take(ROWS)
        .map(|c| {
            let mut traits: Vec<&(String, u8)> = c.traits.iter().collect();
            traits.sort_by_key(|(id, tier)| std::cmp::Reverse(s.traits.get(id).and_then(|t| t.breakpoints.get(tier.saturating_sub(1) as usize)).copied().unwrap_or(0)));
            with_stats(json!({"champions": c.units.iter().map(|u| s.unit_name(u)).collect::<Vec<_>>(), "traits": traits.iter().map(|(id, t)| trait_label(s, id, *t)).collect::<Vec<_>>()}), &c.stats)
        })
        .collect();
    let meta: Vec<Value> = comps_of_boards(&result.boards, &s.comps)
        .iter()
        .take(5)
        .filter_map(|share| s.comps.iter().find(|c| c.id == share.comp_id).map(|c| json!({"comp": c.title, "sample_boards": share.boards, "avg_place": round2(share.avg_place)})))
        .collect();
    json!({
        "overall": stats_json(&result.stats),
        "rank_filter_widened": result.filter_adjusted,
        "best_champions_to_add": named(&result.units, &|id, _| s.unit_name(id)),
        "items": {"on_champion": result.items_on.as_deref().map(|u| s.unit_name(u)), "best": named(&result.items, &|id, _| s.item_name(id))},
        "best_traits_to_add": named(&result.traits, &|id, tier| trait_label(s, id, tier)),
        "item_sets_most_played": builds,
        "exact_boards_most_played": {"board_size": result.comp_size, "rows": exact},
        "meta_comps_of_sample_boards": {"sample_size": result.boards.len(), "comps": meta},
        "breakdown": split_json(s, result),
        "failed_tables": result.missing,
    })
}

pub struct ExploreCombination;

impl ChatTool for ExploreCombination {
    fn name(&self) -> &'static str {
        "explore_combination"
    }
    fn description(&self) -> &'static str {
        "Trang Khám phá (MetaTFT Explorer): thống kê mọi tổ hợp bất kỳ (kể cả đội ngoài meta / đội dị) gồm tướng (sao tối thiểu), \
trang bị (có thể trên một tướng), tộc hệ (số tướng tối thiểu), cấp người chơi; các điều kiện là AND. Trả về hạng TB / top 4 / \
thắng / số trận, tướng - đồ - tộc nên thêm, bộ đồ hay dùng của tướng đầu tiên, các bàn cờ đầy đủ hay gặp (board_size tướng) và \
đội meta tương ứng, cộng một bảng breakdown (dư +1 tộc / cấp / server / rank). Dùng khi hỏi 'X với Y có mạnh không', \
'đội dị/ngoài meta dùng X', 'X nên cầm gì', 'cấp 8 hay 9', 'có nên cầm ấn/thêm tướng tộc', 'đội này mạnh ở rank/server nào'."
    }
    fn parameters(&self, _ctx: &ToolContext) -> Value {
        json!({"type": "object", "properties": {
            "champions": {"type": "array", "items": {"type": "object", "properties": {
                "name": {"type": "string"}, "min_star": {"type": "integer", "description": "1-3, mặc định 1"}}, "required": ["name"]},
                "description": "Tướng phải có trên bàn; tướng đầu tiên là tướng được xem đồ / bộ đồ"},
            "items": {"type": "array", "items": {"type": "object", "properties": {
                "name": {"type": "string"}, "on_champion": {"type": "string", "description": "Tướng phải cầm món này (bỏ trống = ở đâu cũng được)"},
                "count": {"type": "integer", "description": "Số món tối thiểu (1-3), VD 2 Kiếm Tử Thần = 2"}}, "required": ["name"]}},
            "traits": {"type": "array", "items": {"type": "object", "properties": {
                "name": {"type": "string"}, "min_units": {"type": "integer", "description": "Số tướng tộc tối thiểu, VD 4 = Classical 4 trở lên; bỏ trống = mốc đầu"}}, "required": ["name"]}},
            "level": {"type": "integer", "description": "Cấp người chơi cuối trận (đúng cấp này)"},
            "board_size": {"type": "integer", "enum": COMP_SIZES, "description": "Số tướng của bảng 'bàn cờ đầy đủ', mặc định 8"},
            "breakdown": {"type": "string", "enum": ["extra_traits", "level", "server", "rank"],
                "description": "Phân tích thêm: extra_traits (mặc định) = dư +1/+2 tướng tộc (ấn, tướng thừa) có tốt hơn không; level = \
theo cấp người chơi cuối trận (so cấp 8 với 9); server / rank = \
theo server hoặc bậc rank (popularity 1.0 = phổ biến như trung bình, 2.0 = gấp đôi; rank bỏ qua bộ lọc rank)"}}})
    }
    fn label(&self, args: &Value) -> String {
        let names: Vec<String> = ["champions", "items", "traits"]
            .iter()
            .flat_map(|k| args[*k].as_array().cloned().unwrap_or_default())
            .filter_map(|v| v["name"].as_str().or(v.as_str()).map(str::to_string))
            .chain(args["level"].as_u64().map(|l| format!("cấp {l}")))
            .collect();
        if names.is_empty() { "Khám phá toàn bộ ván".into() } else { format!("Khám phá tổ hợp: {}", names.join(" + ")) }
    }
    fn run(&self, ctx: &ToolContext, args: &Value) -> Result<Value> {
        let s = &ctx.snapshot;
        let (query, unknown) = query_from_args(s, args);
        if !unknown.is_empty() {
            bail!("Không nhận ra: {}. Tra lại bằng lookup_game_entities rồi gọi lại.", unknown.join(", "));
        }
        let size = args["board_size"].as_u64().and_then(|n| u8::try_from(n).ok()).filter(|n| COMP_SIZES.contains(n)).unwrap_or(DEFAULT_COMP_SIZE);
        let split = args["breakdown"].as_str().and_then(SplitKind::from_key).unwrap_or_default();
        let result = fetch_explorer(&query, s.filter.clone(), ExplorerOptions { comp_size: size, split }, false)?;
        let mut out = result_json(s, &result);
        out["query_understood_as"] = query_json(s, &query);
        out["patch"] = json!(s.patch);
        out["data"] = json!(format!("{} · {} ngày", s.filter.rank.label(), s.filter.days));
        Ok(out)
    }
}
