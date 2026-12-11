//! Raw `tft-stat-api/unit_detail_overall` and `unit_detail_items` responses, the two endpoints
//! behind MetaTFT's unit page (`/units/<id>`). Lenient: every field defaults, so a changed or
//! partial answer degrades to an emptier page instead of an error.
//!
//! - overall: `levels` (places per star level Ã— item count), `dates` (places per day Ã— patch),
//!   `games` (all games per day Ã— patch), `position` (boards per hex cell, 1-28).
//! - items: `items` (`DA_Item-1` rows: places while the unit held it) and `builds`
//!   (`DA_A|DA_B|DA_C` rows: the unit's whole item set).

use crate::metatft_raw_models::null_as_default;
use serde::{Deserialize, Deserializer};

/// Placements 1st..8th; shorter arrays are zero-padded by `places8`.
pub(crate) fn places8<'de, D: Deserializer<'de>>(d: D) -> Result<[u64; 8], D::Error> {
    let v: Vec<u64> = null_as_default(d)?;
    let mut out = [0u64; 8];
    for (slot, n) in out.iter_mut().zip(v) {
        *slot = n;
    }
    Ok(out)
}

/// `["19.1","c"]` â†’ "19.1c".
fn patch_label<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let v: Vec<String> = null_as_default(d)?;
    Ok(v.concat())
}

/// MetaTFT sends `"1"` strings here; accept numbers too.
fn small_numbers<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
    let v: Vec<serde_json::Value> = null_as_default(d)?;
    Ok(v.iter().map(|x| x.as_u64().or_else(|| x.as_str().and_then(|s| s.parse().ok())).unwrap_or(0) as u8).collect())
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RawLevel {
    #[serde(default, deserialize_with = "places8")]
    pub places: [u64; 8],
    /// `[star, number of items]`.
    #[serde(default, deserialize_with = "small_numbers")]
    pub lvl_items: Vec<u8>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RawDate {
    #[serde(default, deserialize_with = "null_as_default")]
    pub day: u32,
    #[serde(default, deserialize_with = "patch_label", rename = "patch")]
    pub patch: String,
    #[serde(default, deserialize_with = "places8")]
    pub places: [u64; 8],
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RawGames {
    #[serde(default, deserialize_with = "null_as_default")]
    pub day: u32,
    #[serde(default, deserialize_with = "patch_label", rename = "patch")]
    pub patch: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub count: u64,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RawPosition {
    /// "cell_19".
    #[serde(default, deserialize_with = "null_as_default")]
    pub position: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub count: u64,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RawOverall {
    #[serde(default, deserialize_with = "null_as_default")]
    pub levels: Vec<RawLevel>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub dates: Vec<RawDate>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub games: Vec<RawGames>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub position: Vec<RawPosition>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RawItemRow {
    #[serde(default, deserialize_with = "places8")]
    pub places: [u64; 8],
    /// "DA_ThiefsGloves-1" (`-2` = the second copy on the same unit).
    #[serde(default, rename = "itemName", deserialize_with = "null_as_default")]
    pub item_name: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RawBuildRow {
    #[serde(default, deserialize_with = "places8")]
    pub places: [u64; 8],
    /// "DA_A|DA_B|DA_C" (1-3 items).
    #[serde(default, rename = "buildNames", deserialize_with = "null_as_default")]
    pub build_names: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RawItems {
    #[serde(default, deserialize_with = "null_as_default")]
    pub items: Vec<RawItemRow>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub builds: Vec<RawBuildRow>,
}

/// Both answers for one unit.
#[derive(Debug, Clone, Default)]
pub struct UnitDetailRaw {
    pub overall: RawOverall,
    pub items: RawItems,
}
