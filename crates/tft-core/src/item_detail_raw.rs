//! Raw `tft-stat-api/item_detail` and `item_stage_detail` responses, the two endpoints behind
//! MetaTFT's item page (`/items/<id>`). Lenient like `unit_detail_raw`: every field defaults.
//!
//! - detail: `dates` (item places per day × patch), `games` (all games per day × patch),
//!   `units` (places of each unit while holding the item), `units_overall` (all games of each unit).
//! - stages: `stage` (rounds where a unit held the item: count + rounds won), `stage_games` (every
//!   round of that stage), `units_stage` (the same per holder).

use crate::metatft_raw_models::null_as_default;
use crate::unit_detail_raw::{RawDate, RawGames, places8};
use serde::{Deserialize, Deserializer};

/// MetaTFT sends stages as `"2"`; accept numbers too (0 = unknown, dropped later).
fn stage_number<'de, D: Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
    let v: serde_json::Value = null_as_default(d)?;
    Ok(v.as_u64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())).unwrap_or(0).min(u8::MAX as u64) as u8)
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RawUnitPlaces {
    #[serde(default, deserialize_with = "null_as_default")]
    pub unit: String,
    #[serde(default, deserialize_with = "places8")]
    pub places: [u64; 8],
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RawItemDetail {
    #[serde(default, deserialize_with = "null_as_default")]
    pub dates: Vec<RawDate>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub games: Vec<RawGames>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub units: Vec<RawUnitPlaces>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub units_overall: Vec<RawUnitPlaces>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RawStageCount {
    #[serde(default, deserialize_with = "stage_number")]
    pub stage: u8,
    #[serde(default, deserialize_with = "null_as_default")]
    pub count: u64,
    /// Rounds won.
    #[serde(default, deserialize_with = "null_as_default")]
    pub win: u64,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RawUnitStage {
    #[serde(default, deserialize_with = "null_as_default")]
    pub unit: String,
    #[serde(default, deserialize_with = "stage_number")]
    pub stage: u8,
    #[serde(default, deserialize_with = "null_as_default")]
    pub count: u64,
    #[serde(default, deserialize_with = "null_as_default")]
    pub win: u64,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RawItemStages {
    #[serde(default, deserialize_with = "null_as_default")]
    pub stage: Vec<RawStageCount>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub stage_games: Vec<RawStageCount>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub units_stage: Vec<RawUnitStage>,
}

/// Both answers for one item.
#[derive(Debug, Clone, Default)]
pub struct ItemDetailRaw {
    pub detail: RawItemDetail,
    pub stages: RawItemStages,
}
