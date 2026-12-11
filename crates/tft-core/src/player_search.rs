//! MetaTFT player search by name ("YBY1" → every `YBY1#TAG` it knows, any region), the same
//! endpoint the website's search box uses. Lets the AI chat find a player from a bare name.
//! Responses go through the HTTP disk cache (10 minutes), so repeated questions cost nothing.

use crate::http_json_cache::get_cached_json;
use crate::metatft_client::http_client;
use anyhow::{Context, Result, anyhow};
use serde::Deserialize;

const SEARCH_API: &str = "https://api.metatft.com/public/search/";
const SEARCH_TTL_MS: u64 = 10 * 60 * 1000;

#[derive(Deserialize)]
struct RawSearch {
    #[serde(default)]
    data: Vec<RawHit>,
}

#[derive(Deserialize)]
struct RawHit {
    #[serde(default)]
    region: String,
    #[serde(default)]
    riot_id: String,
    #[serde(default)]
    rating: Option<String>,
    #[serde(default)]
    rating_num_played: Option<u32>,
    #[serde(default)]
    profile_icon_id: Option<u32>,
}

/// One search result.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerHit {
    /// MetaTFT spelling, upper-case (`VN2`).
    pub region: String,
    /// `Tên#TAG`.
    pub riot_id: String,
    /// "EMERALD III 75 LP", empty when unranked.
    pub rating: String,
    /// Ranked games of the current set.
    pub games: u32,
    /// League profile icon id (0 = unknown).
    pub profile_icon_id: u32,
}

/// `…/public/search/YBY1%23` — the name plus `#` (the site asks "name with any tag").
pub fn search_url(name: &str) -> Result<reqwest::Url> {
    let name = name.trim().trim_end_matches('#');
    anyhow::ensure!(!name.is_empty(), "Thiếu tên người chơi");
    let mut url = reqwest::Url::parse(SEARCH_API).context("URL không hợp lệ")?;
    url.path_segments_mut().map_err(|_| anyhow!("URL không hợp lệ"))?.pop_if_empty().push(&format!("{name}#"));
    Ok(url)
}

/// Hits whose name (before `#`) equals `name`, case-insensitive, in MetaTFT's order.
pub fn parse_search(json: &str, name: &str) -> Result<Vec<PlayerHit>> {
    let raw: RawSearch = serde_json::from_str(json).context("Kết quả tìm người chơi không hợp lệ")?;
    Ok(hits_named(raw, name))
}

fn hits_named(raw: RawSearch, name: &str) -> Vec<PlayerHit> {
    let wanted = name.trim().trim_end_matches('#').to_lowercase();
    raw.data
        .into_iter()
        .filter(|h| h.riot_id.rsplit_once('#').is_some_and(|(n, _)| n.trim().to_lowercase() == wanted))
        .map(|h| PlayerHit { region: h.region.to_uppercase(), riot_id: h.riot_id, rating: h.rating.unwrap_or_default(), games: h.rating_num_played.unwrap_or(0), profile_icon_id: h.profile_icon_id.unwrap_or(0) })
        .collect()
}

/// Every known `name#TAG`. Blocking (network unless cached).
pub fn search_players(name: &str) -> Result<Vec<PlayerHit>> {
    let url = search_url(name)?;
    let raw: RawSearch = get_cached_json(&http_client()?, url.as_str(), SEARCH_TTL_MS, false)?;
    Ok(hits_named(raw, name))
}
