//! Region ladder ("Bảng xếp hạng") from MetaTFT's public leaderboard endpoint (unofficial, personal
//! use only): `https://api.metatft.com/tft-leaderboard/v2/<region>?offset=0&limit=1000` returns the
//! top 1000 ranked players of a server (Challenger → Diamond), with games / wins / placement sum.
//! There is no top-4 count in the response. Goes through `http_json_cache` (TTL 15 min).
//! Blocking: call it off the UI thread.

use crate::http_json_cache::get_cached_json;
use crate::metatft_client::http_client;
use anyhow::{Result, ensure};
use serde::Deserialize;

const LEADERBOARD_API: &str = "https://api.metatft.com/tft-leaderboard/v2";
/// The API returns at most this many rows per region (`meta.total` is 1000).
const LIMIT: usize = 1000;
const TTL_LADDER_MS: u64 = 15 * 60 * 1000;

/// One ladder row.
#[derive(Debug, Clone, PartialEq)]
pub struct LadderEntry {
    pub rank: u32,
    /// "Tên#TAG".
    pub riot_id: String,
    /// "CHALLENGER I 1020 LP".
    pub rating_text: String,
    pub games: u32,
    pub wins: u32,
    /// Sum of final placements over `games` (avg = sum / games).
    pub place_sum: u32,
}

impl LadderEntry {
    /// Average placement, `None` without games.
    pub fn avg_place(&self) -> Option<f32> {
        (self.games > 0).then(|| self.place_sum as f32 / self.games as f32)
    }

    /// Share of first places in percent, `None` without games.
    pub fn win_pct(&self) -> Option<f32> {
        (self.games > 0).then(|| self.wins as f32 * 100. / self.games as f32)
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct RawLadder {
    #[serde(default)]
    data: Vec<RawRow>,
}

#[derive(Debug, Default, Deserialize)]
struct RawRow {
    #[serde(default)]
    riot_id: String,
    #[serde(default)]
    rating: String,
    #[serde(default)]
    rank: u32,
    #[serde(default)]
    stats: RawStats,
}

#[derive(Debug, Default, Deserialize)]
struct RawStats {
    #[serde(default)]
    num_played: u32,
    #[serde(default)]
    place_sum: u32,
    #[serde(default)]
    wins: u32,
}

impl RawLadder {
    /// Rows with a Riot ID, ordered by rank (rows without a rank keep their API position at the end).
    pub fn into_entries(self) -> Vec<LadderEntry> {
        let mut entries: Vec<LadderEntry> = self
            .data
            .into_iter()
            .filter(|r| !r.riot_id.trim().is_empty())
            .map(|r| LadderEntry {
                rank: r.rank,
                riot_id: r.riot_id,
                rating_text: r.rating,
                games: r.stats.num_played,
                wins: r.stats.wins,
                place_sum: r.stats.place_sum,
            })
            .collect();
        entries.sort_by_key(|e| if e.rank == 0 { u32::MAX } else { e.rank });
        entries
    }
}

/// Parses a raw API body (used by tests and the cached fetch).
pub fn parse_ladder(json: &str) -> Result<Vec<LadderEntry>> {
    Ok(serde_json::from_str::<RawLadder>(json)?.into_entries())
}

/// The ladder of `region` (platform id such as "VN2"; letters/digits only). `force` = "Làm mới".
pub fn fetch_ladder(region: &str, force: bool) -> Result<Vec<LadderEntry>> {
    let region = region.trim().to_ascii_lowercase();
    ensure!(!region.is_empty() && region.chars().all(|c| c.is_ascii_alphanumeric()), "máy chủ không hợp lệ: {region:?}");
    let client = http_client()?;
    let url = format!("{LEADERBOARD_API}/{region}?offset=0&limit={LIMIT}");
    let raw: RawLadder = get_cached_json(&client, &url, TTL_LADDER_MS, force)?;
    let entries = raw.into_entries();
    ensure!(!entries.is_empty(), "MetaTFT không trả về bảng xếp hạng cho {}", region.to_uppercase());
    Ok(entries)
}
