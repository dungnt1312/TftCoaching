//! Normalized meta data the app renders and scores against, built from one MetaTFT refresh
//! (`meta_snapshot_builder`) and cached on disk as-is (`meta_cache_store`). Names are localized
//! (Vietnamese when available); unknown ids fall back to a readable form of the raw id.

use crate::meta_stats_filter::StatsFilter;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Bumped whenever the cached shape or derived fields change; older caches are refetched.
pub const SNAPSHOT_FORMAT_VERSION: u32 = 8;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MetaSnapshot {
    #[serde(default)]
    pub format_version: u32,
    /// "19.1c".
    pub patch: String,
    /// "TFTSet19".
    pub set_name: String,
    pub fetched_at_ms: u64,
    pub filter: StatsFilter,
    /// Sorted best first (lowest average placement).
    pub comps: Vec<MetaComp>,
    /// Keyed by asset name (`DA_Thresh19`), the id GEP and every stats API use.
    pub units: HashMap<String, UnitInfo>,
    /// Keyed by item apiName (`DA_InfinityEdge`, `DA_Component_BFSword`).
    pub items: HashMap<String, ItemInfo>,
    /// Keyed by trait apiName (`DA_Virtuosos19`).
    pub traits: HashMap<String, TraitInfo>,
    /// Keyed by augment apiName (`DA_TheDrop`).
    pub augments: HashMap<String, AugmentInfo>,
    /// Per champion, best average placement first.
    pub unit_stats: Vec<EntityStat>,
    /// Per item, best average placement first.
    pub item_stats: Vec<EntityStat>,
    /// Per (trait, tier), best average placement first; `id` is the trait apiName.
    pub trait_stats: Vec<TraitStat>,
    /// MetaTFT's curated augment tier list (S, A, B, ...).
    pub augment_tiers: Vec<AugmentTier>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UnitInfo {
    pub name: String,
    pub cost: u8,
    /// Trait apiNames.
    pub traits: Vec<String>,
    /// Most played items on this champion (MetaTFT `unit_items_processed`).
    pub best_items: Vec<String>,
    /// Ability for the hover card / detail (None when the lookup has none).
    #[serde(default)]
    pub ability: Option<AbilityInfo>,
    /// Base stats at 1★ (None when the lookup has none).
    #[serde(default)]
    pub stats: Option<UnitBaseStats>,
    /// Localized role label ("Pháp Sư Đỡ Đòn", …), empty when unknown.
    #[serde(default)]
    pub role: String,
    /// Set mechanic: the unit only appears in the shop after this is unlocked (None = always).
    #[serde(default)]
    pub unlock: Option<UnitUnlock>,
    /// Riot's Team Planner id of the champion (`riot_team_planner_code`); None when unknown.
    #[serde(default)]
    pub planner_code: Option<u16>,
}

/// How a locked unit is unlocked in a game (MetaTFT lookup `unit.unlock`).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct UnitUnlock {
    /// Player level required first (None = any level).
    pub level_required: Option<u8>,
    /// Localized conditions, plain text ("Có 85 Vàng trở lên khi kết thúc giao tranh.").
    pub conditions: Vec<String>,
}

impl UnitUnlock {
    /// One line: "Cấp 7+ · Có 85 Vàng trở lên khi kết thúc giao tranh."
    pub fn summary(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if let Some(level) = self.level_required {
            parts.push(format!("Cấp {level}+"));
        }
        parts.extend(self.conditions.iter().cloned());
        parts.join(" · ")
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AbilityInfo {
    pub name: String,
    /// Plain text with numbers resolved; per-star values as "25/38/124" (1★/2★/3★).
    pub desc: String,
    /// Extra lines MetaTFT shows under the description ("Sát Thương Vĩ Cầm: 25/38/124"), resolved.
    pub footer: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct UnitBaseStats {
    pub hp: f64,
    pub damage: f64,
    pub armor: f64,
    pub magic_resist: f64,
    pub attack_speed: f64,
    pub range: f64,
    pub mana: f64,
    pub initial_mana: f64,
    pub crit_chance: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemKind {
    Component,
    #[default]
    Completed,
    Emblem,
    Artifact,
    Radiant,
    Other,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ItemInfo {
    pub name: String,
    /// Two components for a completed item, empty for components/specials.
    pub recipe: Vec<String>,
    /// Plain text (MetaTFT markup resolved to its numbers).
    pub desc: String,
    pub kind: ItemKind,
    /// Stat bonuses with numbers ("35% SMCK · 35% Chí mạng"), empty when none.
    #[serde(default)]
    pub stat_line: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TraitInfo {
    pub name: String,
    /// MetaTFT icon file stem (`t_traiticon_19_beachpop`).
    pub icon_slug: String,
    pub desc: String,
    /// Units needed for each tier (`[2, 4, 6]`).
    pub breakpoints: Vec<u32>,
    /// Per breakpoint `(units, effect text)` with the numbers filled in ("+15% SMPT"); a tier
    /// without text is left out.
    #[serde(default)]
    pub effects: Vec<(u32, String)>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AugmentInfo {
    pub name: String,
    pub desc: String,
    /// MetaTFT icon file stem (`t_augmenticon_thedrop`).
    pub icon_file: String,
    pub rarity: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MetaComp {
    pub id: String,
    /// "Cổ Điển Jhin" — from MetaTFT's comp name parts, localized.
    pub title: String,
    pub units: Vec<String>,
    /// (trait apiName, active tier) of the final board.
    pub traits: Vec<(String, u8)>,
    pub carries: Vec<CarryBuild>,
    pub levelling: Option<String>,
    pub stats: CompStats,
    /// S/A/B/C by average placement (cut-offs come from the mainstream comps, see the builder).
    #[serde(default)]
    pub tier: CompTier,
    /// Raw MetaTFT difficulty score (lower = harder to play well).
    #[serde(default)]
    pub difficulty: Option<f64>,
    /// Dễ / Trung bình / Khó, ranked against the other comps of the same snapshot (bottom quarter
    /// of scores = hard, top quarter = easy) so it never depends on a set's absolute numbers.
    #[serde(default)]
    pub difficulty_level: Option<Difficulty>,
    /// Average copies of this comp per 8-player lobby (MetaTFT's "Tỉ lệ chọn", e.g. 0.87).
    #[serde(default)]
    pub pick_rate: f64,
    /// MetaTFT's "Situational": needs a specific augment or a held emblem
    /// (`meta_snapshot_builder::is_situational`); hidden unless the "Tình huống" toggle is on.
    #[serde(default)]
    pub situational: bool,
    /// Average placement of the last days minus the earlier days: negative = improving, positive
    /// = getting worse. `None` when the daily trend is too thin to say.
    #[serde(default)]
    pub trend: Option<f64>,
    /// Units of `units` the comp plays at 3★.
    #[serde(default)]
    pub three_star: Vec<String>,
}

/// Tier letter shown on the comp list.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompTier {
    S,
    A,
    B,
    #[default]
    C,
}

impl CompTier {
    pub fn letter(self) -> &'static str {
        match self {
            CompTier::S => "S",
            CompTier::A => "A",
            CompTier::B => "B",
            CompTier::C => "C",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
}

impl Difficulty {
    pub fn label(self) -> &'static str {
        match self {
            Difficulty::Easy => "Dễ",
            Difficulty::Medium => "Trung bình",
            Difficulty::Hard => "Khó",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CarryBuild {
    pub unit: String,
    pub items: Vec<String>,
    /// Average placement when the carry holds exactly this build.
    pub avg_place: f64,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct CompStats {
    pub games: f64,
    pub avg_place: f64,
    /// 0..1
    pub top4: f64,
    /// 0..1
    pub win: f64,
}

/// Placement stats of one champion or item.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntityStat {
    pub id: String,
    pub stats: CompStats,
    /// 0..1 share of boards (games / total boards in the sample).
    pub play_rate: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TraitStat {
    pub id: String,
    pub tier: u8,
    pub stats: CompStats,
    pub play_rate: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AugmentTier {
    pub label: String,
    /// "#ff7e83".
    pub color: String,
    pub augments: Vec<String>,
}

impl MetaSnapshot {
    pub fn unit_name(&self, id: &str) -> String {
        self.units.get(id).map(|u| u.name.clone()).unwrap_or_else(|| pretty_id(id))
    }

    pub fn unit_cost(&self, id: &str) -> u8 {
        self.units.get(id).map(|u| u.cost).unwrap_or(1)
    }

    pub fn item_name(&self, id: &str) -> String {
        self.items.get(id).map(|i| i.name.clone()).unwrap_or_else(|| pretty_id(id))
    }

    pub fn trait_name(&self, id: &str) -> String {
        self.traits.get(id).map(|t| t.name.clone()).unwrap_or_else(|| pretty_id(id))
    }

    pub fn augment_name(&self, id: &str) -> String {
        self.augments.get(id).map(|a| a.name.clone()).unwrap_or_else(|| pretty_id(id))
    }

    /// Champions a player can field (cost ≥ 1 with traits; Set 19 has 7-cost ones), cheapest first.
    pub fn champion_pool(&self) -> Vec<(&str, &UnitInfo)> {
        let mut pool: Vec<(&str, &UnitInfo)> =
            self.units.iter().filter(|(_, u)| (1..=10).contains(&u.cost) && !u.traits.is_empty()).map(|(id, u)| (id.as_str(), u)).collect();
        // Ids sorted first so the shortest/canonical alias of a multi-asset unit wins the dedupe.
        pool.sort_by(|a, b| a.0.len().cmp(&b.0.len()).then_with(|| a.0.cmp(b.0)));
        let mut seen = std::collections::HashSet::new();
        pool.retain(|(_, u)| seen.insert(u.name.clone()));
        pool.sort_by(|a, b| a.1.cost.cmp(&b.1.cost).then_with(|| a.1.name.cmp(&b.1.name)));
        pool
    }

    /// Item ids of one kind, sorted by name.
    pub fn items_of_kind(&self, kind: ItemKind) -> Vec<&str> {
        let mut ids: Vec<&str> = self.items.iter().filter(|(_, i)| i.kind == kind).map(|(id, _)| id.as_str()).collect();
        ids.sort_by_key(|id| self.item_name(id));
        ids
    }

    /// Components to prioritise for a comp: every component needed to craft the carries' items
    /// (a component item counts once, a completed item/emblem counts its two recipe parts),
    /// most needed first. Artifacts and items without a recipe are skipped.
    pub fn component_priority(&self, comp: &MetaComp) -> Vec<(String, u32)> {
        let mut counts: HashMap<String, u32> = HashMap::new();
        for item in comp.carries.iter().flat_map(|c| c.items.iter()) {
            match self.items.get(item) {
                Some(info) if info.kind == ItemKind::Component => *counts.entry(item.clone()).or_default() += 1,
                Some(info) if info.recipe.len() == 2 => {
                    for part in &info.recipe {
                        *counts.entry(part.clone()).or_default() += 1;
                    }
                }
                _ => {}
            }
        }
        let mut out: Vec<(String, u32)> = counts.into_iter().collect();
        out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| self.item_name(&a.0).cmp(&self.item_name(&b.0))));
        out
    }

    /// Item crafted from two components (either order): completed items and emblems
    /// (Spatula/Pan + X); a completed item wins if both exist.
    pub fn item_from_components(&self, a: &str, b: &str) -> Option<&str> {
        let matches = |i: &ItemInfo| i.recipe.len() == 2 && ((i.recipe[0] == a && i.recipe[1] == b) || (i.recipe[0] == b && i.recipe[1] == a));
        let found = |kind: ItemKind| self.items.iter().find(|(_, i)| i.kind == kind && matches(i)).map(|(id, _)| id.as_str());
        found(ItemKind::Completed).or_else(|| found(ItemKind::Emblem))
    }
}

/// `DA_Component_BFSword` → `BFSword`, `DA_Thresh19` → `Thresh` (last resort for unknown ids).
pub fn pretty_id(id: &str) -> String {
    let last = id.rsplit('_').next().unwrap_or(id);
    last.trim_end_matches(|c: char| c.is_ascii_digit()).to_string()
}

/// Stats from `places` = [p1..p8(, total)]: games, avg place, top4 rate, win rate.
pub fn stats_from_places(places: &[f64]) -> Option<CompStats> {
    let counts = places.get(..8)?;
    let games: f64 = counts.iter().sum();
    if games <= 0. {
        return None;
    }
    let weighted: f64 = counts.iter().enumerate().map(|(i, n)| (i as f64 + 1.) * n).sum();
    Some(CompStats { games, avg_place: weighted / games, top4: counts[..4].iter().sum::<f64>() / games, win: counts[0] / games })
}
