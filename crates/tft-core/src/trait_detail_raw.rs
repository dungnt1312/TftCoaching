//! Raw `tft-stat-api/trait_detail` response, the endpoint behind MetaTFT's trait page
//! (`/traits/<id>`). Lenient like `item_detail_raw`: every field defaults.
//!
//! - `overall`: one row, places of every board with the trait (or with the asked breakpoint only).
//! - `units`: places of those boards per fielded unit. A unit fielded twice counts twice.
//!
//! The answer also carries `traits` / `extra_traits` (partner traits, units above the breakpoint),
//! which we do not show. It has no per-day rows, so there is no trend.

use crate::metatft_explorer_result::BreakdownRow;
use crate::metatft_raw_models::null_as_default;
use crate::unit_detail_raw::places8;
use serde::Deserialize;

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RawTraitOverall {
    #[serde(default, deserialize_with = "places8")]
    pub places: [u64; 8],
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RawTraitUnit {
    /// Unit id ("DA_Thresh19"); MetaTFT names the field in the plural.
    #[serde(default, rename = "units", deserialize_with = "null_as_default")]
    pub unit: String,
    #[serde(default, deserialize_with = "places8")]
    pub places: [u64; 8],
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RawTraitDetail {
    #[serde(default, deserialize_with = "null_as_default")]
    pub overall: Vec<RawTraitOverall>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub units: Vec<RawTraitUnit>,
}

/// Both answers for one trait (at one breakpoint or all of them).
#[derive(Debug, Clone, Default)]
pub struct TraitDetailRaw {
    pub detail: RawTraitDetail,
    /// Items on those boards (explorer `items_unique`); `None` when that request failed.
    pub items: Option<Vec<BreakdownRow>>,
}
