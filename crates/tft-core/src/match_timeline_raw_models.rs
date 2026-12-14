//! Raw "app match" JSON of MetaTFT (a game recorded by its desktop app), one entry per round.
//! Lenient: every field may be missing, null or of another type (the recorder writes "" for an
//! unknown number), which reads as "nothing" instead of failing the whole match. Augment and win-chance fields are deliberately
//! never read (Riot policy); `match_timeline` normalizes what is left.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct RawAppMatch {
    /// JSON text: an array of `RawStage`.
    #[serde(deserialize_with = "lenient")]
    pub stage_data: String,
    #[serde(deserialize_with = "lenient")]
    pub summoner_name: String,
    #[serde(deserialize_with = "lenient")]
    pub tagline: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct RawStage {
    #[serde(deserialize_with = "lenient")]
    pub match_info: RawStageInfo,
    #[serde(deserialize_with = "lenient")]
    pub me: RawMe,
    #[serde(deserialize_with = "lenient")]
    pub roster: RawRoster,
    #[serde(deserialize_with = "lenient")]
    pub round_start_health: RawRoster,
    #[serde(deserialize_with = "lenient")]
    pub board: RawBoard,
    #[serde(deserialize_with = "lenient")]
    pub matchup_boards: RawMatchup,
    #[serde(deserialize_with = "lenient")]
    pub bench: RawBench,
    #[serde(deserialize_with = "lenient")]
    pub item_bench: Vec<RawItemBench>,
    #[serde(deserialize_with = "lenient")]
    pub shops: Vec<RawShop>,
    #[serde(deserialize_with = "lenient")]
    pub damage_tracker: Vec<RawTeamDamage>,
    /// Shops seen this round; the first one is free, the rest are rolls.
    #[serde(deserialize_with = "number")]
    pub rerolls: f64,
    /// Player looked at → ms ("" = own board).
    #[serde(deserialize_with = "lenient")]
    pub scouting_duration: BTreeMap<String, f64>,
    /// Results of every round so far ("3-2" → player → result).
    #[serde(deserialize_with = "lenient")]
    pub outcomes: BTreeMap<String, BTreeMap<String, RawOutcome>>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct RawStageInfo {
    #[serde(deserialize_with = "lenient")]
    pub round_type: RawRoundType,
    #[serde(deserialize_with = "lenient")]
    pub round_outcome: BTreeMap<String, RawOutcome>,
    #[serde(deserialize_with = "lenient")]
    pub opponent: RawOpponent,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct RawRoundType {
    #[serde(deserialize_with = "lenient")]
    pub stage: String,
    #[serde(rename = "type", deserialize_with = "lenient")]
    pub kind: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct RawOutcome {
    #[serde(deserialize_with = "lenient")]
    pub outcome: String,
    #[serde(deserialize_with = "lenient")]
    pub tag_line: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct RawOpponent {
    #[serde(deserialize_with = "lenient")]
    pub name: String,
    #[serde(deserialize_with = "lenient")]
    pub tag_line: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct RawMe {
    #[serde(deserialize_with = "optional_number")]
    pub gold: Option<f64>,
    #[serde(deserialize_with = "optional_number")]
    pub health: Option<f64>,
    #[serde(deserialize_with = "lenient")]
    pub xp: RawXp,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct RawXp {
    #[serde(deserialize_with = "number")]
    pub level: f64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct RawRoster {
    #[serde(deserialize_with = "lenient")]
    pub player_status: BTreeMap<String, RawStatus>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct RawStatus {
    #[serde(deserialize_with = "number")]
    pub health: f64,
    #[serde(deserialize_with = "lenient")]
    pub tag_line: String,
    #[serde(deserialize_with = "lenient")]
    pub localplayer: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct RawBoard {
    #[serde(deserialize_with = "lenient")]
    pub board_pieces: BTreeMap<String, RawPiece>,
    #[serde(deserialize_with = "lenient")]
    pub opponent_board_pieces: BTreeMap<String, RawPiece>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct RawBench {
    #[serde(deserialize_with = "lenient")]
    pub bench_pieces: BTreeMap<String, RawPiece>,
}

/// A champion on "cell_N" of the board / bench.
#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct RawPiece {
    #[serde(deserialize_with = "lenient")]
    pub name: String,
    /// Stars, as text ("2").
    #[serde(deserialize_with = "text_or_number")]
    pub level: String,
    #[serde(deserialize_with = "lenient")]
    pub item_1: String,
    #[serde(deserialize_with = "lenient")]
    pub item_2: String,
    #[serde(deserialize_with = "lenient")]
    pub item_3: String,
}

/// Both boards as they stood when the fight started.
#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct RawMatchup {
    #[serde(deserialize_with = "lenient")]
    pub player_board: Vec<RawMatchupUnit>,
    #[serde(deserialize_with = "lenient")]
    pub opponent_board: Vec<RawMatchupUnit>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct RawMatchupUnit {
    #[serde(deserialize_with = "lenient")]
    pub unit: String,
    #[serde(deserialize_with = "number")]
    pub tier: f64,
    #[serde(deserialize_with = "lenient")]
    pub items: Vec<String>,
    /// "D1" (own side) / "D_7" (opponent side): row A = front … D = back, column 1–7.
    #[serde(deserialize_with = "lenient")]
    pub loc: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct RawItemBench {
    #[serde(deserialize_with = "lenient")]
    pub summoner: String,
    #[serde(deserialize_with = "lenient")]
    pub tag_line: String,
    #[serde(deserialize_with = "lenient")]
    pub bench_items: Vec<RawBenchItem>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct RawBenchItem {
    #[serde(deserialize_with = "lenient")]
    pub name: String,
    #[serde(deserialize_with = "number")]
    pub count: f64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct RawShop {
    #[serde(deserialize_with = "lenient")]
    pub shop_pieces: BTreeMap<String, RawShopPiece>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct RawShopPiece {
    #[serde(deserialize_with = "lenient")]
    pub name: String,
    #[serde(deserialize_with = "lenient")]
    pub bought: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct RawTeamDamage {
    /// 0 = the recorded player, 1 = the opponent.
    #[serde(deserialize_with = "lenient")]
    pub team: u8,
    #[serde(deserialize_with = "lenient")]
    pub units: Vec<RawUnitDamage>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct RawUnitDamage {
    #[serde(deserialize_with = "lenient")]
    pub name: String,
    #[serde(deserialize_with = "number")]
    pub phy_dmg: f64,
    #[serde(deserialize_with = "number")]
    pub mag_dmg: f64,
    #[serde(deserialize_with = "number")]
    pub true_dmg: f64,
    #[serde(deserialize_with = "number")]
    pub total_dmg: f64,
    #[serde(deserialize_with = "number")]
    pub total_blocked: f64,
    #[serde(deserialize_with = "number")]
    pub shielded: f64,
    #[serde(deserialize_with = "number")]
    pub healed: f64,
}

/// The value when it has the expected shape, else the default.
fn lenient<'de, D: Deserializer<'de>, T: Default + DeserializeOwned>(d: D) -> Result<T, D::Error> {
    Ok(serde_json::from_value(Value::deserialize(d)?).unwrap_or_default())
}

/// 12, 12.5 or "12" → number; anything else → `None`.
fn optional_number<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    })
}

pub(crate) fn number<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    Ok(optional_number(d)?.unwrap_or_default())
}

/// "2", 2 or null → text.
fn text_or_number<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::String(s) => s,
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    })
}
