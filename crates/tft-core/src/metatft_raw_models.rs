//! Raw shapes of the (unofficial) MetaTFT JSON stat endpoints, as observed on 2026-12-10 (Set 19).
//! Every field is lenient (missing or null → default) so a renamed field degrades the data instead
//! of failing the whole refresh; `meta_snapshot_builder` turns these into the normalized model.
//! The set lookup (names, icons, recipes) lives in `metatft_raw_lookup`.

use serde::{Deserialize, Deserializer};
use std::collections::HashMap;

/// Missing *or null* → the type default (MetaTFT sends `"name": null` for some units).
pub(crate) fn null_as_default<'de, D: Deserializer<'de>, T: Default + Deserialize<'de>>(d: D) -> Result<T, D::Error> {
    Option::<T>::deserialize(d).map(Option::unwrap_or_default)
}

/// `GET tft-stat-api/patch` → `{"patch":"19.1","b_patch_version":"c",...}`.
#[derive(Debug, Default, Deserialize)]
pub struct RawPatch {
    #[serde(default, deserialize_with = "null_as_default")]
    pub patch: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub b_patch_version: String,
}

/// `GET tft-comps-api/comps_data?queue=1100`.
#[derive(Debug, Default, Deserialize)]
pub struct RawCompsData {
    #[serde(default, deserialize_with = "null_as_default")]
    pub results: RawCompsResults,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawCompsResults {
    #[serde(default, deserialize_with = "null_as_default")]
    pub data: RawCompsInner,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawCompsInner {
    #[serde(default, deserialize_with = "null_as_default")]
    pub tft_set: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub cluster_details: HashMap<String, RawCluster>,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawNamePart {
    #[serde(default, deserialize_with = "null_as_default")]
    pub name: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawCluster {
    /// "DA_Galio19, DA_Jhin19, ..." — the comp's final board.
    #[serde(default, deserialize_with = "null_as_default")]
    pub units_string: String,
    /// "DA_Jazz19_2, DA_Virtuosos19_2, ..." — trait apiName + "_" + active tier.
    #[serde(default, deserialize_with = "null_as_default")]
    pub traits_string: String,
    /// "DA_Virtuosos19, DA_Jhin19" — what MetaTFT shows as the comp name.
    #[serde(default, deserialize_with = "null_as_default")]
    pub name_string: String,
    /// The displayed name parts, in MetaTFT's order: `[{"name":"DA_Juggernaut19","type":"trait"},
    /// {"name":"DA_Ashe19","type":"unit"}]` (trait first, then the main carry unit(s)).
    #[serde(default, deserialize_with = "null_as_default")]
    pub name: Vec<RawNamePart>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub overall: Option<RawCountAvg>,
    /// Best 3-item builds per carry of this comp.
    #[serde(default, deserialize_with = "null_as_default")]
    pub builds: Vec<RawBuild>,
    /// "Fast 8", "lvl 6", ... (string in practice; kept as Value to stay lenient).
    #[serde(default, deserialize_with = "null_as_default")]
    pub levelling: serde_json::Value,
    /// Play-skill gap score (`diff_pick - diff_place`); lower = harder. Absent on some clusters.
    #[serde(default, deserialize_with = "null_as_default")]
    pub difficulty: Option<f64>,
    /// One row per day (oldest first); the first and last days are partial.
    #[serde(default, deserialize_with = "null_as_default")]
    pub trends: Vec<RawTrendDay>,
    /// Units this comp usually plays at 3★ (reroll comps).
    #[serde(default, deserialize_with = "null_as_default")]
    pub stars: Vec<String>,
    /// Most held items with `pcnt` = copies per board (MetaTFT: an emblem at >= 0.5 makes the comp
    /// "situational").
    #[serde(default, deserialize_with = "null_as_default", rename = "top_itemNames")]
    pub top_items: Vec<RawTopItem>,
    /// Cluster centre (unit weights); MetaTFT never lists a comp whose largest weight is below 1.
    #[serde(default, deserialize_with = "null_as_default")]
    pub centroid: Vec<f64>,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawTopItem {
    #[serde(default, deserialize_with = "null_as_default", rename = "itemNames")]
    pub item: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub pcnt: f64,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawTrendDay {
    #[serde(default, deserialize_with = "null_as_default")]
    pub count: f64,
    #[serde(default, deserialize_with = "null_as_default")]
    pub avg: f64,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawCountAvg {
    #[serde(default, deserialize_with = "null_as_default")]
    pub count: f64,
    #[serde(default, deserialize_with = "null_as_default")]
    pub avg: f64,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawBuild {
    #[serde(default, deserialize_with = "null_as_default")]
    pub unit: String,
    #[serde(default, deserialize_with = "null_as_default", rename = "buildName")]
    pub build_name: Vec<String>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub count: f64,
    #[serde(default, deserialize_with = "null_as_default")]
    pub avg: f64,
}

/// Any placement table (`comps_stats`, `tft-stat-api/units|items_matches|traits`):
/// `{"results":[{"<cluster|unit|itemName|trait>": "...", "places":[p1..p8(,total)]}]}`.
#[derive(Debug, Default, Deserialize)]
pub struct RawPlacesStats {
    #[serde(default, deserialize_with = "null_as_default")]
    pub results: Vec<RawStatRow>,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawStatRow {
    #[serde(default, deserialize_with = "null_as_default")]
    pub cluster: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub unit: String,
    #[serde(default, deserialize_with = "null_as_default", rename = "itemName")]
    pub item_name: String,
    /// Trait apiName + "_" + tier (`DA_Arcanist19_2`).
    #[serde(default, deserialize_with = "null_as_default", rename = "trait")]
    pub trait_tier: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub places: Vec<f64>,
}

impl RawStatRow {
    /// The row's id, whichever table it comes from.
    pub fn key(&self) -> &str {
        [&self.cluster, &self.unit, &self.item_name, &self.trait_tier].into_iter().find(|k| !k.is_empty()).map(String::as_str).unwrap_or("")
    }
}

/// `GET tft-comps-api/unit_items_processed` → `{"units":{"DA_X":{"pick":..,"items":[{"itemName":..}]}}}`.
#[derive(Debug, Default, Deserialize)]
pub struct RawUnitItems {
    #[serde(default, deserialize_with = "null_as_default")]
    pub units: HashMap<String, RawUnitItemsEntry>,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawUnitItemsEntry {
    #[serde(default, deserialize_with = "null_as_default")]
    pub pick: f64,
    #[serde(default, deserialize_with = "null_as_default")]
    pub items: Vec<RawItemRef>,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawItemRef {
    #[serde(default, deserialize_with = "null_as_default", rename = "itemName")]
    pub item_name: String,
}

/// `GET tft-stat-api/augments_tiers` — MetaTFT's curated augment tier list
/// (`content.content.tierList[]`: `{label, color, content:[{id}]}`).
#[derive(Debug, Default, Deserialize)]
pub struct RawAugmentTiers {
    #[serde(default, deserialize_with = "null_as_default")]
    pub content: RawAugmentTiersOuter,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawAugmentTiersOuter {
    #[serde(default, deserialize_with = "null_as_default")]
    pub content: RawAugmentTiersInner,
    #[serde(default, deserialize_with = "null_as_default")]
    pub updated_at: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawAugmentTiersInner {
    #[serde(default, deserialize_with = "null_as_default", rename = "tierList")]
    pub tier_list: Vec<RawAugmentTier>,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawAugmentTier {
    #[serde(default, deserialize_with = "null_as_default")]
    pub label: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub color: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub content: Vec<RawTierEntry>,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawTierEntry {
    #[serde(default, deserialize_with = "null_as_default")]
    pub id: String,
}

/// Everything one refresh downloads.
#[derive(Debug, Default)]
pub struct RawSources {
    pub patch: RawPatch,
    pub comps: RawCompsData,
    pub comp_stats: RawPlacesStats,
    pub lookup: crate::metatft_raw_lookup::RawLookup,
    pub unit_stats: RawPlacesStats,
    pub item_stats: RawPlacesStats,
    pub trait_stats: RawPlacesStats,
    pub unit_items: RawUnitItems,
    pub augment_tiers: RawAugmentTiers,
}
