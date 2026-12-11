//! AI chat tool `lookup_game_entities`: what a champion, item, trait or augment does, by name
//! (e.g. the three augment names the model read off a screenshot). Augments come with their
//! description, rarity and MetaTFT's curated tier label only — never win rates or placements.

use crate::llm_chat_tool_meta::best_match;
use crate::llm_chat_tool_registry::{ChatTool, ToolContext, string_list};
use crate::meta_snapshot::{ItemKind, MetaSnapshot};
use serde_json::{Value, json};

/// Most names one call may look up (a screenshot has 3 augments; a board ~10 units).
pub(crate) const LOOKUP_MAX_NAMES: usize = 15;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Champion,
    Item,
    Trait,
    Augment,
}

fn item_kind_label(kind: ItemKind) -> &'static str {
    match kind {
        ItemKind::Component => "component",
        ItemKind::Completed => "completed",
        ItemKind::Emblem => "emblem",
        ItemKind::Artifact => "artifact",
        ItemKind::Radiant => "radiant",
        ItemKind::Other => "other",
    }
}

fn describe(s: &MetaSnapshot, kind: Kind, id: &str) -> Value {
    match kind {
        Kind::Champion => {
            let u = &s.units[id];
            json!({
                "kind": "champion", "name": u.name, "cost": u.cost, "role": u.role,
                "traits": u.traits.iter().map(|t| s.trait_name(t)).collect::<Vec<_>>(),
                "ability": u.ability.as_ref().map(|a| json!({"name": a.name, "desc": a.desc, "extra": a.footer})),
                "common_items": u.best_items.iter().map(|i| s.item_name(i)).collect::<Vec<_>>(),
            })
        }
        Kind::Item => {
            let i = &s.items[id];
            json!({
                "kind": "item", "name": i.name, "type": item_kind_label(i.kind),
                "recipe": i.recipe.iter().map(|c| s.item_name(c)).collect::<Vec<_>>(),
                "stats": i.stat_line, "desc": i.desc,
            })
        }
        Kind::Trait => {
            let t = &s.traits[id];
            json!({"kind": "trait", "name": t.name, "desc": t.desc, "breakpoints": t.effects.iter().map(|(n, e)| format!("{n}: {e}")).collect::<Vec<_>>()})
        }
        Kind::Augment => {
            let a = &s.augments[id];
            let tier = s.augment_tiers.iter().find(|t| t.augments.iter().any(|x| x == id)).map(|t| t.label.clone());
            json!({"kind": "augment", "name": a.name, "rarity": a.rarity, "desc": a.desc, "metatft_curated_tier": tier})
        }
    }
}

/// Best match of `name` among the requested kinds (all kinds when `only` is None).
fn find(s: &MetaSnapshot, name: &str, only: Option<Kind>) -> Option<(Kind, String)> {
    let wanted = |k: Kind| only.is_none_or(|o| o == k);
    let mut best: Option<(u32, Kind, String)> = None;
    let mut consider = |kind: Kind, found: Option<(u32, &str)>| {
        if let Some((score, id)) = found {
            if best.as_ref().is_none_or(|(b, _, _)| score > *b) {
                best = Some((score, kind, id.to_string()));
            }
        }
    };
    if wanted(Kind::Champion) {
        consider(Kind::Champion, best_match(name, s.units.iter().filter(|(_, u)| !u.traits.is_empty()).map(|(id, u)| (id.as_str(), u.name.clone()))));
    }
    if wanted(Kind::Item) {
        consider(Kind::Item, best_match(name, s.items.iter().map(|(id, i)| (id.as_str(), i.name.clone()))));
    }
    if wanted(Kind::Trait) {
        consider(Kind::Trait, best_match(name, s.traits.iter().map(|(id, t)| (id.as_str(), t.name.clone()))));
    }
    if wanted(Kind::Augment) {
        consider(Kind::Augment, best_match(name, s.augments.iter().map(|(id, a)| (id.as_str(), a.name.clone()))));
    }
    best.map(|(_, kind, id)| (kind, id))
}

fn lookup_entities(s: &MetaSnapshot, args: &Value) -> Value {
    let only = match args["kind"].as_str().unwrap_or("any") {
        "champion" => Some(Kind::Champion),
        "item" => Some(Kind::Item),
        "trait" => Some(Kind::Trait),
        "augment" => Some(Kind::Augment),
        _ => None,
    };
    let names = args["names"].as_array().cloned().unwrap_or_default();
    let results: Vec<Value> = names
        .iter()
        .filter_map(|n| n.as_str())
        .take(LOOKUP_MAX_NAMES)
        .map(|name| match find(s, name, only) {
            Some((kind, id)) => {
                let mut v = describe(s, kind, &id);
                v["query"] = json!(name);
                v
            }
            None => json!({"query": name, "found": false}),
        })
        .collect();
    json!({"results": results})
}

pub struct LookupGameEntities;

impl ChatTool for LookupGameEntities {
    fn name(&self) -> &'static str {
        "lookup_game_entities"
    }
    fn description(&self) -> &'static str {
        "Tra mô tả tướng (kỹ năng, tộc hệ, đồ hay dùng) / trang bị (công thức, chỉ số) / tộc hệ (mốc) / lõi (mô tả, bậc, xếp hạng tham khảo MetaTFT) theo tên tiếng Việt hoặc tiếng Anh, VD tên 3 lõi đọc được trong ảnh."
    }
    fn parameters(&self, _ctx: &ToolContext) -> Value {
        json!({"type": "object", "properties": {"names": {"type": "array", "items": {"type": "string"}, "description": "Tối đa 15 tên"},
            "kind": {"type": "string", "enum": ["any", "champion", "item", "trait", "augment"]}}, "required": ["names"]})
    }
    fn label(&self, args: &Value) -> String {
        format!("Tra cứu: {}", string_list(args, "names").join(", "))
    }
    fn run(&self, ctx: &ToolContext, args: &Value) -> anyhow::Result<Value> {
        Ok(lookup_entities(&ctx.snapshot, args))
    }
}
