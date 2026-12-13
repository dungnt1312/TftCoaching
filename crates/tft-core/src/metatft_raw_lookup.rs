//! Raw shape of the set lookup `data.metatft.com/lookups/<Set>_latest_<locale>.json` (only the
//! parts we use): units, traits (with breakpoints), items (recipes), augments. Lenient like
//! `metatft_raw_models`.

use crate::metatft_raw_models::null_as_default;
use serde::Deserialize;
use std::collections::HashMap;

/// `curveValues` / `curveTable`: row name → `[[column, value], ...]`. Kept as loose JSON and read
/// leniently by the builder (a malformed row only loses that one number).
pub type RawCurves = HashMap<String, serde_json::Value>;

#[derive(Debug, Default, Deserialize)]
pub struct RawLookup {
    #[serde(default, deserialize_with = "null_as_default")]
    pub units: Vec<RawLookupUnit>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub traits: Vec<RawLookupTrait>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub items: Vec<RawLookupItem>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub augments: Vec<RawLookupAugment>,
    /// `DA_Role_*` id → localized role label.
    #[serde(default, deserialize_with = "null_as_default")]
    pub roles: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawLookupUnit {
    #[serde(default, deserialize_with = "null_as_default", rename = "apiName")]
    pub api_name: String,
    /// GEP and the comps API name units by these (`DA_Thresh19`).
    #[serde(default, deserialize_with = "null_as_default", rename = "assetNames")]
    pub asset_names: Vec<String>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub name: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub cost: Option<f64>,
    #[serde(default, deserialize_with = "null_as_default", rename = "traitApiNames")]
    pub trait_api_names: Vec<String>,
    /// `DA_Role_*` id, localized through `RawLookup::roles`.
    #[serde(default, deserialize_with = "null_as_default")]
    pub role: String,
    /// Base stats (`hp`, `damage`, `armor`, `magicResist`, `attackSpeed`, `range`, `mana`,
    /// `initialMana`, `critChance`); loose JSON so one odd value only loses that stat.
    #[serde(default, deserialize_with = "null_as_default")]
    pub stats: HashMap<String, serde_json::Value>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub ability: Option<RawUnitAbility>,
    /// Rows the ability text's `<TFTCurveTable row=.../>` refers to (`curveTable` is read second).
    #[serde(default, deserialize_with = "null_as_default", rename = "curveValues")]
    pub curve_values: RawCurves,
    #[serde(default, deserialize_with = "null_as_default", rename = "curveTable")]
    pub curve_table: RawCurves,
    /// Set mechanic: units that are not in the shop until a condition is met.
    #[serde(default, deserialize_with = "null_as_default")]
    pub unlock: Option<RawUnitUnlock>,
    /// Riot's Team Planner id (1001 for Ahri in Set 19; the same number as CommunityDragon's
    /// `team_planner_code`). Missing on forms that are not in the planner (Nidalee's cougar).
    #[serde(default, deserialize_with = "null_as_default", rename = "codeValue")]
    pub code_value: Option<f64>,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawUnitUnlock {
    /// Player level needed before the condition counts (e.g. 7 for Pyke).
    #[serde(default, deserialize_with = "null_as_default", rename = "levelRequired")]
    pub level_required: Option<f64>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub conditions: Vec<RawUnlockCondition>,
    /// Hand-written summary, used when the conditions have no resolved text.
    #[serde(default, deserialize_with = "null_as_default")]
    pub manual_conditions: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawUnlockCondition {
    /// Localized text with numbers already resolved.
    #[serde(default, deserialize_with = "null_as_default")]
    pub text: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawUnitAbility {
    #[serde(default, deserialize_with = "null_as_default")]
    pub name: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub desc: String,
    /// `"TFTCalculationAttributes.X"` → `[1★, 2★, 3★, 4★]` values (index 0 is 1★).
    #[serde(default, deserialize_with = "null_as_default", rename = "attributeValues")]
    pub attribute_values: HashMap<String, serde_json::Value>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub footer: Vec<RawAbilityFooter>,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawAbilityFooter {
    #[serde(default, deserialize_with = "null_as_default")]
    pub desc: String,
    /// `false` = MetaTFT hides the line.
    #[serde(default, deserialize_with = "null_as_default")]
    pub show: Option<bool>,
    /// Rows private to this footer line; the unit's own curves are the fallback.
    #[serde(default, deserialize_with = "null_as_default", rename = "curveValues")]
    pub curve_values: RawCurves,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawLookupTrait {
    #[serde(default, deserialize_with = "null_as_default", rename = "apiName")]
    pub api_name: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub name: String,
    /// English name; MetaTFT's trait icon file is its slug (`classical.png`).
    #[serde(default, deserialize_with = "null_as_default")]
    pub en_name: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub desc: String,
    /// `T_TraitIcon_19_BeachPop` → MetaTFT icon file `t_traiticon_19_beachpop.png`.
    #[serde(default, deserialize_with = "null_as_default")]
    pub icon: String,
    /// One entry per tier; `minUnits` is the breakpoint.
    #[serde(default, deserialize_with = "null_as_default")]
    pub effects: Vec<RawTraitEffect>,
    /// Numbers the `<TFTCurveTable row=.../>` markup in `desc` refers to.
    #[serde(default, deserialize_with = "null_as_default", rename = "curveValues")]
    pub curve_values: RawCurves,
    /// Superset of `curveValues` (extra rows used by the game only); read second.
    #[serde(default, deserialize_with = "null_as_default", rename = "curveTable")]
    pub curve_table: RawCurves,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawTraitEffect {
    #[serde(default, deserialize_with = "null_as_default", rename = "minUnits")]
    pub min_units: u32,
    /// "(2) <TFTCurveTable row=\"X\" column=\"1\"/> Giáp" — this tier's effect line.
    #[serde(default, deserialize_with = "null_as_default")]
    pub desc: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawLookupItem {
    #[serde(default, deserialize_with = "null_as_default", rename = "apiName")]
    pub api_name: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub name: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub desc: String,
    /// Stat bonuses as `<TFTCurveTable row=.. icon=.. type="stat"/>` tags.
    #[serde(default, deserialize_with = "null_as_default", rename = "statLine")]
    pub stat_line: String,
    /// The two components of a completed item (`DA_Component_BFSword`, ...); empty otherwise.
    #[serde(default, deserialize_with = "null_as_default")]
    pub composition: Vec<String>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub tags: Vec<String>,
    /// Numbers the `<TFTCurveTable row=.../>` markup in `desc` refers to.
    #[serde(default, deserialize_with = "null_as_default", rename = "curveValues")]
    pub curve_values: RawCurves,
    /// Superset of `curveValues` (extra rows used by the game only); read second.
    #[serde(default, deserialize_with = "null_as_default", rename = "curveTable")]
    pub curve_table: RawCurves,
}

#[derive(Debug, Default, Deserialize)]
pub struct RawLookupAugment {
    #[serde(default, deserialize_with = "null_as_default", rename = "apiName")]
    pub api_name: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub name: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub desc: String,
    /// `T_AugmentIcon_X` → MetaTFT icon file `t_augmenticon_x.png`.
    #[serde(default, deserialize_with = "null_as_default")]
    pub icon: String,
    /// "Silver" / "Gold" / "Prismatic".
    #[serde(default, deserialize_with = "null_as_default")]
    pub rarity: String,
    /// Numbers the `<TFTCurveTable row=.../>` markup in `desc` refers to.
    #[serde(default, deserialize_with = "null_as_default", rename = "curveValues")]
    pub curve_values: RawCurves,
    /// Superset of `curveValues` (extra rows used by the game only); read second.
    #[serde(default, deserialize_with = "null_as_default", rename = "curveTable")]
    pub curve_table: RawCurves,
}
