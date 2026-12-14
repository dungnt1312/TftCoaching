//! Raw MetaTFT profile response (`/public/profile/lookup_by_riotid`). Lenient: every field may be
//! missing or null. Augments and other players' ids are deliberately never read (Riot TOS); the
//! looked-up player's own little legend (cosmetic portrait) is read since 2026-12, at the owner's
//! request, to match MetaTFT's match rows — `player_profile` normalizes what is left.

use crate::metatft_raw_models::null_as_default;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize, Default)]
pub(crate) struct RawProfile {
    #[serde(default, deserialize_with = "null_as_default")]
    pub summoner: RawSummoner,
    #[serde(default, deserialize_with = "null_as_default")]
    pub ranked: RawRanked,
    #[serde(default, deserialize_with = "null_as_default")]
    pub matches: Vec<RawMatch>,
    /// Games recorded by MetaTFT's desktop app (one `RawAppMatchLink` per game, read one by one:
    /// a bad entry must not cost the whole profile).
    #[serde(default, deserialize_with = "null_as_default")]
    pub app_matches: Vec<serde_json::Value>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub ranked_rating_changes: Vec<RawRatingChange>,
    /// set name ("TFTSet18") → queue id ("1100") → final rank of that set.
    #[serde(default, deserialize_with = "null_as_default")]
    pub rating_history: BTreeMap<String, BTreeMap<String, RawRanked>>,
    /// queue id ("1100") → placement counts of the current set.
    #[serde(default, deserialize_with = "null_as_default")]
    pub ranked_season_stats: BTreeMap<String, RawSeasonStats>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub server_rank: RawServerRank,
}

#[derive(Deserialize, Default)]
pub(crate) struct RawAppMatchLink {
    #[serde(default, deserialize_with = "null_as_default")]
    pub match_data_url: String,
    /// Upload time (epoch ms): a few seconds after the player went out of the game.
    #[serde(default, deserialize_with = "null_as_default")]
    pub created_timestamp: u64,
}

#[derive(Deserialize, Default)]
pub(crate) struct RawRatingChange {
    #[serde(default, deserialize_with = "null_as_default")]
    pub num_games: u32,
    #[serde(default, deserialize_with = "null_as_default")]
    pub rating_text: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub rating_numeric: i32,
    #[serde(default, deserialize_with = "null_as_default")]
    pub tft_set_name: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub queue_id: u32,
    /// UTC time of the snapshot, "2026-12-10T08:34:11.996" (empty when missing).
    #[serde(default, deserialize_with = "null_as_default")]
    pub created_timestamp: String,
}

#[derive(Deserialize, Default)]
pub(crate) struct RawSummoner {
    #[serde(default, deserialize_with = "null_as_default")]
    pub puuid: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub riot_id: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub summoner_level: u32,
    /// League profile icon id (picture shown in the profile card / search suggestions).
    #[serde(default, deserialize_with = "null_as_default")]
    pub profile_icon_id: u32,
}

#[derive(Deserialize, Default)]
pub(crate) struct RawRanked {
    #[serde(default, deserialize_with = "null_as_default")]
    pub num_games: u32,
    #[serde(default, deserialize_with = "null_as_default")]
    pub rating_text: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub rating_numeric: i32,
    #[serde(default, deserialize_with = "null_as_default")]
    pub peak_rating: String,
    /// When MetaTFT last read this rank, "2026-12-10T08:34:11.996611" (UTC, no zone suffix).
    #[serde(default, deserialize_with = "null_as_default")]
    pub timestamp: String,
}

#[derive(Deserialize, Default)]
pub(crate) struct RawSeasonStats {
    #[serde(default, deserialize_with = "null_as_default")]
    pub placements: Vec<u32>,
}

#[derive(Deserialize, Default)]
pub(crate) struct RawServerRank {
    #[serde(default, deserialize_with = "null_as_default")]
    pub rank: u32,
    #[serde(default, deserialize_with = "null_as_default")]
    pub total: u32,
}

#[derive(Deserialize, Default)]
pub(crate) struct RawMatch {
    #[serde(default, deserialize_with = "null_as_default")]
    pub riot_match_id: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub match_data_url: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub placement: u8,
    #[serde(default, deserialize_with = "null_as_default")]
    pub match_timestamp: u64,
    #[serde(default, deserialize_with = "null_as_default")]
    pub queue_id: u32,
    #[serde(default, deserialize_with = "null_as_default")]
    pub avg_rating: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub patch: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub game_duration: u32,
    #[serde(default, deserialize_with = "null_as_default")]
    pub tft_set: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub summary: RawSummary,
}

#[derive(Deserialize, Default)]
pub(crate) struct RawSummary {
    #[serde(default, deserialize_with = "null_as_default")]
    pub level: u8,
    #[serde(default, deserialize_with = "null_as_default")]
    pub last_round: u8,
    /// Seconds into the game when the player went out.
    #[serde(default, deserialize_with = "crate::match_timeline_raw_models::number")]
    pub time_eliminated: f64,
    /// The player's own little legend (tactician) UUID, shown as the match row's portrait.
    #[serde(default, deserialize_with = "null_as_default")]
    pub little_legend: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub units: Vec<RawUnit>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub traits: Vec<String>,
    /// The player's own rating when the match started (0 = unknown / unranked).
    #[serde(default, deserialize_with = "null_as_default")]
    pub player_rating_numeric: i32,
}

#[derive(Deserialize, Default)]
pub(crate) struct RawUnit {
    #[serde(default, deserialize_with = "null_as_default")]
    pub character_id: String,
    #[serde(default, deserialize_with = "null_as_default")]
    pub tier: u8,
    #[serde(default, rename = "itemNames", deserialize_with = "null_as_default")]
    pub item_names: Vec<String>,
}
