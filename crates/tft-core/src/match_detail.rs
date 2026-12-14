//! Full lobby of one finished match (MetaTFT's copy of Riot's match JSON, linked from each
//! profile match as `match_data_url`): every player's placement, level, last round, gold left,
//! board, traits and rank. Post-game public data only — augments are never read (MetaTFT strips
//! them anyway). A finished match never changes, so it is cached for a long time and only fetched
//! when the user opens that match. Blocking — call off the UI thread.

use crate::http_json_cache::get_cached_json;
use crate::metatft_client::http_client;
use crate::metatft_raw_models::null_as_default;
use crate::player_profile::MatchUnit;
use anyhow::{Context, Result, anyhow};
use serde::Deserialize;
use std::collections::HashMap;

/// Match JSON is immutable; season cleanup still prunes it after 14 days unused.
const MATCH_TTL_MS: u64 = 30 * 24 * 60 * 60 * 1000;

/// One active trait of a lobby board.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LobbyTrait {
    pub id: String,
    pub num_units: u8,
    /// Riot style: 1 bronze, 2 silver, 3 gold (unique), 4 gold/chromatic, 5 prismatic.
    pub style: u8,
    /// Breakpoint reached (1-based) and how many breakpoints the trait has.
    pub tier_current: u8,
    pub tier_total: u8,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct LobbyPlayer {
    /// "Name#TAG" at match time (empty when Riot hid it).
    pub riot_id: String,
    /// Riot's permanent player id (matches `PlayerProfile::puuid` across renames).
    pub puuid: String,
    pub placement: u8,
    pub level: u8,
    /// Riot round index the player was eliminated in (or the last round, for the winner).
    pub last_round: u8,
    pub gold_left: u32,
    pub time_eliminated_s: u32,
    pub players_eliminated: u32,
    /// Ranked rating text at match time ("GOLD III 84 LP"), empty when unknown.
    pub rank_text: String,
    pub units: Vec<MatchUnit>,
    /// Active traits (tier ≥ 1), strongest style first.
    pub traits: Vec<LobbyTrait>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MatchDetail {
    pub match_id: String,
    pub queue_id: u32,
    pub patch: String,
    pub game_length_s: u32,
    pub timestamp_ms: u64,
    /// Sorted by placement (1st first).
    pub players: Vec<LobbyPlayer>,
}

impl MatchDetail {
    /// Index of a player in the lobby: by puuid when known (names change), else by Riot ID
    /// (case-insensitive).
    pub fn player_index(&self, puuid: &str, riot_id: &str) -> Option<usize> {
        if !puuid.is_empty() {
            if let Some(i) = self.players.iter().position(|p| p.puuid == puuid) {
                return Some(i);
            }
        }
        let wanted = riot_id.trim().to_lowercase();
        self.players.iter().position(|p| !p.riot_id.is_empty() && p.riot_id.to_lowercase() == wanted)
    }

    /// Platform of the match ("VN2_1667224643" → "VN2"), empty when unknown.
    pub fn platform(&self) -> &str {
        self.match_id.split_once('_').map(|(p, _)| p).unwrap_or("")
    }
}

/// Match files are linked from a web response: only MetaTFT's own https hosts are fetched.
pub(crate) fn ensure_metatft_url(url: &str) -> Result<()> {
    let parsed = reqwest::Url::parse(url).context("link trận không hợp lệ")?;
    let host = parsed.host_str().unwrap_or("");
    anyhow::ensure!(parsed.scheme() == "https" && (host == "metatft.com" || host.ends_with(".metatft.com")), "link trận không phải của MetaTFT");
    Ok(())
}

/// Downloads (or reuses the cached) lobby of a match. Only MetaTFT https URLs are fetched.
pub fn fetch_match_detail(url: &str, force: bool) -> Result<MatchDetail> {
    ensure_metatft_url(url)?;
    let client = http_client()?;
    let raw: RawMatchJson = get_cached_json(&client, url, MATCH_TTL_MS, force).map_err(|err| {
        let text = format!("{err:#}");
        if text.contains("HTTP 404") || text.contains("HTTP 403") { anyhow!("MetaTFT chưa có dữ liệu chi tiết trận này") } else { err }
    })?;
    detail_from_raw(raw)
}

/// Parses a match JSON body (tests use a fixture).
pub fn parse_match_detail(json: &str) -> Result<MatchDetail> {
    detail_from_raw(serde_json::from_str(json).context("dữ liệu trận không đúng định dạng")?)
}

fn detail_from_raw(raw: RawMatchJson) -> Result<MatchDetail> {
    anyhow::ensure!(!raw.info.participants.is_empty(), "dữ liệu trận không có người chơi");
    let ranks: HashMap<&str, &str> =
        raw.metatft.participant_info.iter().filter(|p| !p.puuid.is_empty()).map(|p| (p.puuid.as_str(), p.ranked.rating_text.as_str())).collect();
    let mut players: Vec<LobbyPlayer> = raw
        .info
        .participants
        .iter()
        .map(|p| {
            let riot_id = if p.riot_id_game_name.is_empty() { String::new() } else { format!("{}#{}", p.riot_id_game_name, p.riot_id_tagline) };
            let mut traits: Vec<LobbyTrait> = p
                .traits
                .iter()
                .filter(|t| t.tier_current > 0 && !t.name.is_empty())
                .map(|t| LobbyTrait { id: t.name.clone(), num_units: t.num_units, style: t.style, tier_current: t.tier_current, tier_total: t.tier_total })
                .collect();
            traits.sort_by(|a, b| b.style.cmp(&a.style).then(b.num_units.cmp(&a.num_units)));
            LobbyPlayer {
                riot_id,
                puuid: p.puuid.clone(),
                placement: p.placement,
                level: p.level,
                last_round: p.last_round,
                gold_left: p.gold_left,
                time_eliminated_s: p.time_eliminated as u32,
                players_eliminated: p.players_eliminated,
                rank_text: ranks.get(p.puuid.as_str()).map(|s| s.to_string()).unwrap_or_default(),
                units: p
                    .units
                    .iter()
                    .filter(|u| !u.character_id.is_empty())
                    .map(|u| MatchUnit { id: u.character_id.clone(), stars: u.tier, items: u.item_names.clone() })
                    .collect(),
                traits,
            }
        })
        .collect();
    players.sort_by_key(|p| if p.placement == 0 { u8::MAX } else { p.placement });
    Ok(MatchDetail {
        match_id: raw.metadata.match_id,
        queue_id: raw.info.queue_id,
        patch: raw.metatft.patch,
        game_length_s: raw.info.game_length as u32,
        timestamp_ms: raw.info.game_datetime,
        players,
    })
}

// ---- raw Riot match JSON (lenient; augments / companions / missions never read) ----

#[derive(Deserialize, Default)]
struct RawMatchJson {
    #[serde(default, deserialize_with = "null_as_default")]
    metadata: RawMetadata,
    #[serde(default, deserialize_with = "null_as_default")]
    info: RawInfo,
    #[serde(default, rename = "_metatft", deserialize_with = "null_as_default")]
    metatft: RawMetatftExtra,
}

#[derive(Deserialize, Default)]
struct RawMetadata {
    #[serde(default, deserialize_with = "null_as_default")]
    match_id: String,
}

#[derive(Deserialize, Default)]
struct RawInfo {
    #[serde(default, deserialize_with = "null_as_default")]
    game_datetime: u64,
    #[serde(default, deserialize_with = "null_as_default")]
    game_length: f64,
    #[serde(default, deserialize_with = "null_as_default")]
    queue_id: u32,
    #[serde(default, deserialize_with = "null_as_default")]
    participants: Vec<RawParticipant>,
}

#[derive(Deserialize, Default)]
struct RawParticipant {
    #[serde(default, deserialize_with = "null_as_default")]
    puuid: String,
    #[serde(default, rename = "riotIdGameName", deserialize_with = "null_as_default")]
    riot_id_game_name: String,
    #[serde(default, rename = "riotIdTagline", deserialize_with = "null_as_default")]
    riot_id_tagline: String,
    #[serde(default, deserialize_with = "null_as_default")]
    placement: u8,
    #[serde(default, deserialize_with = "null_as_default")]
    level: u8,
    #[serde(default, deserialize_with = "null_as_default")]
    last_round: u8,
    #[serde(default, deserialize_with = "null_as_default")]
    gold_left: u32,
    #[serde(default, deserialize_with = "null_as_default")]
    time_eliminated: f64,
    #[serde(default, deserialize_with = "null_as_default")]
    players_eliminated: u32,
    #[serde(default, deserialize_with = "null_as_default")]
    units: Vec<RawLobbyUnit>,
    #[serde(default, deserialize_with = "null_as_default")]
    traits: Vec<RawLobbyTrait>,
}

#[derive(Deserialize, Default)]
struct RawLobbyUnit {
    #[serde(default, deserialize_with = "null_as_default")]
    character_id: String,
    #[serde(default, deserialize_with = "null_as_default")]
    tier: u8,
    #[serde(default, rename = "itemNames", deserialize_with = "null_as_default")]
    item_names: Vec<String>,
}

#[derive(Deserialize, Default)]
struct RawLobbyTrait {
    #[serde(default, deserialize_with = "null_as_default")]
    name: String,
    #[serde(default, deserialize_with = "null_as_default")]
    num_units: u8,
    #[serde(default, deserialize_with = "null_as_default")]
    style: u8,
    #[serde(default, deserialize_with = "null_as_default")]
    tier_current: u8,
    #[serde(default, deserialize_with = "null_as_default")]
    tier_total: u8,
}

#[derive(Deserialize, Default)]
struct RawMetatftExtra {
    #[serde(default, deserialize_with = "null_as_default")]
    patch: String,
    #[serde(default, deserialize_with = "null_as_default")]
    participant_info: Vec<RawParticipantInfo>,
}

#[derive(Deserialize, Default)]
struct RawParticipantInfo {
    #[serde(default, deserialize_with = "null_as_default")]
    puuid: String,
    #[serde(default, deserialize_with = "null_as_default")]
    ranked: RawParticipantRank,
}

#[derive(Deserialize, Default)]
struct RawParticipantRank {
    #[serde(default, deserialize_with = "null_as_default")]
    rating_text: String,
}
