//! "Theo dõi" list of the Player page: Riot IDs the user chose to follow (friends, pros), kept in
//! `%APPDATA%\TftCoaching\followed-players.json`. Only (region, Riot ID) is persisted — the
//! followed players' ranks / matches are fetched on demand (through the 10-minute HTTP cache of
//! `fetch_profile`) and summarized in memory, never stored by this module.

use crate::meta_cache_store::cache_dir;
use crate::player_profile::{PlayerProfile, split_riot_id};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

/// Cap of the list: every entry costs one MetaTFT request per refresh.
pub const MAX_FOLLOWED: usize = 12;
/// Placements shown per followed player (newest first).
pub const FORM_GAMES: usize = 8;

/// One followed player. `region` is MetaTFT's upper-case platform ("VN2").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FollowedPlayer {
    pub region: String,
    pub riot_id: String,
}

impl FollowedPlayer {
    pub fn new(region: &str, riot_id: &str) -> Self {
        Self { region: region.trim().to_uppercase(), riot_id: riot_id.trim().to_string() }
    }

    /// Case-insensitive identity (Riot IDs are case-insensitive), used as a map key. Built from
    /// the trimmed name / tag so "A #1" and "a#1" are the same player (same MetaTFT profile).
    pub fn key(&self) -> String {
        let id = match split_riot_id(&self.riot_id) {
            Ok((name, tag)) => format!("{name}#{tag}"),
            Err(_) => self.riot_id.trim().to_string(),
        };
        format!("{}|{}", self.region.to_uppercase(), id.to_lowercase())
    }

    pub fn same_as(&self, region: &str, riot_id: &str) -> bool {
        self.key() == FollowedPlayer::new(region, riot_id).key()
    }
}

/// What the follow strip shows of one player — derived from a fetched profile, memory only.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FollowedSummary {
    /// MetaTFT's spelling of the Riot ID (may differ in case from the followed entry).
    pub riot_id: String,
    pub rank_text: String,
    /// Latest placements, newest first (all queues), at most `FORM_GAMES`.
    pub recent_placements: Vec<u8>,
    /// Start time of the newest match.
    pub last_match_ms: Option<u64>,
    /// LP change of the newest match whose LP change is known (normally the last ranked game).
    pub last_lp_delta: Option<i32>,
}

pub fn summarize_followed(profile: &PlayerProfile) -> FollowedSummary {
    FollowedSummary {
        riot_id: profile.riot_id.clone(),
        rank_text: profile.rank_text.clone(),
        recent_placements: profile.matches.iter().take(FORM_GAMES).map(|m| m.placement).collect(),
        last_match_ms: profile.matches.first().map(|m| m.timestamp_ms),
        last_lp_delta: profile.matches.iter().find(|m| m.lp_delta.is_some()).and_then(|m| m.lp_delta),
    }
}

/// Follows or unfollows `(region, riot_id)`. Following past `MAX_FOLLOWED` is refused (returns
/// an error) rather than silently dropping someone. Returns whether the player is now followed.
pub fn toggle_followed(list: &mut Vec<FollowedPlayer>, region: &str, riot_id: &str) -> Result<bool> {
    if let Some(pos) = list.iter().position(|p| p.same_as(region, riot_id)) {
        list.remove(pos);
        return Ok(false);
    }
    split_riot_id(riot_id)?;
    anyhow::ensure!(!region.trim().is_empty(), "Chưa chọn khu vực");
    anyhow::ensure!(list.len() < MAX_FOLLOWED, "Chỉ theo dõi tối đa {MAX_FOLLOWED} người — bỏ theo dõi bớt trước");
    list.push(FollowedPlayer::new(region, riot_id));
    Ok(true)
}

fn store_file() -> std::path::PathBuf {
    cache_dir().join("followed-players.json")
}

/// The saved list (empty when missing / not a JSON array); invalid or duplicate entries are
/// dropped one by one, so a single bad entry never loses the rest of the list.
pub fn load_followed() -> Vec<FollowedPlayer> {
    let Ok(text) = std::fs::read_to_string(store_file()) else { return Vec::new() };
    let saved: Vec<serde_json::Value> = serde_json::from_str(&text).unwrap_or_default();
    let mut out: Vec<FollowedPlayer> = Vec::new();
    for p in saved.into_iter().filter_map(|v| serde_json::from_value::<FollowedPlayer>(v).ok()) {
        let p = FollowedPlayer::new(&p.region, &p.riot_id);
        if split_riot_id(&p.riot_id).is_ok() && !p.region.is_empty() && !out.iter().any(|q| q.key() == p.key()) && out.len() < MAX_FOLLOWED {
            out.push(p);
        }
    }
    out
}

/// Writes the list atomically (temp file + rename) so a crash never leaves half a file.
pub fn save_followed(list: &[FollowedPlayer]) -> Result<()> {
    let dir = cache_dir();
    std::fs::create_dir_all(&dir).with_context(|| format!("không tạo được {}", dir.display()))?;
    let tmp = dir.join("followed-players.json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(list)?).context("không ghi được followed-players.json")?;
    std::fs::rename(&tmp, store_file()).context("không ghi được followed-players.json")
}
