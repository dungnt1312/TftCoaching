//! Player lookup ("Người chơi" page): fetches a Riot ID's profile + recent matches from MetaTFT's
//! public profile endpoint and normalizes it. Blocking — call off the UI thread.
//! Augments are deliberately never parsed or stored (Riot TOS).

use crate::meta_cache_store::cache_dir;
use crate::http_json_cache::get_cached_json;
use crate::metatft_client::http_client;
use crate::player_profile_raw_models::{RawAppMatchLink, RawMatch, RawProfile, RawRanked};
use anyhow::{Context, Result, anyhow};
use serde::{Deserialize, Serialize};

const PROFILE_API: &str = "https://api.metatft.com/public/profile/lookup_by_riotid";
/// How many latest matches `summarize` looks at.
pub const SUMMARY_GAMES: usize = 20;

/// MetaTFT's ranked queue id (normal ranked TFT).
pub const RANKED_QUEUE: u32 = 1100;
/// Normal (unranked) TFT.
pub const NORMAL_QUEUE: u32 = 1090;
/// A rating jump bigger than this between two consecutive ranked games means games are missing
/// from the history (or decay), so no LP change is shown for that match.
const MAX_LP_DELTA: i32 = 200;
/// A recording is uploaded 10–40 s after the player goes out; anything further off belongs to
/// another game (the next closest one is always many minutes away).
const RECORDING_TOLERANCE_MS: u64 = 120 * 1000;

/// One unit on the final board of a match.
#[derive(Debug, Clone, PartialEq)]
pub struct MatchUnit {
    pub id: String,
    pub stars: u8,
    pub items: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlayerMatch {
    pub placement: u8,
    pub timestamp_ms: u64,
    pub queue_id: u32,
    pub patch: String,
    pub duration_s: u32,
    pub level: u8,
    /// Lobby average rating text, e.g. "GRANDMASTER I 632 LP" (empty when unknown).
    pub lobby_rating: String,
    pub units: Vec<MatchUnit>,
    /// (trait id, tier) — only traits the player had at least at tier 1.
    pub traits: Vec<(String, u8)>,
    /// Round the player was eliminated in (or the last round played); 0 when unknown.
    pub last_round: u8,
    /// Little legend (tactician) id the player used, a UUID; empty when unknown. Cosmetic only.
    pub tactician: String,
    /// Riot match id ("VN2_1667224643"); empty when unknown.
    pub match_id: String,
    /// MetaTFT's full match JSON (whole lobby), e.g. "https://matches3.metatft.com/VN2_1.json".
    pub detail_url: String,
    /// Round-by-round recording (`match_timeline`); empty unless the player had MetaTFT's app on.
    pub timeline_url: String,
    /// Ranked LP won/lost in this match (rating after − before); `None` for non-ranked games or
    /// when the rating before/after is unknown.
    pub lp_delta: Option<i32>,
    /// Ranked rating (MetaTFT tier+LP number) right after this match; `None` for non-ranked games
    /// or when unknown (e.g. the newest match when MetaTFT read the rank before it).
    pub rating_after: Option<i32>,
}

/// One ranked rating snapshot of the current set (MetaTFT `ranked_rating_changes`).
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct LpPoint {
    /// Ranked games played this set when the snapshot was taken.
    pub games: u32,
    /// "GOLD II 71 LP".
    pub rating_text: String,
    /// Tier + LP on one scale (MetaTFT's number: higher = better), for trends.
    pub rating_numeric: i32,
    /// When the snapshot was taken (epoch ms, UTC); 0 when MetaTFT gave no/invalid time.
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlayerProfile {
    pub riot_id: String,
    /// Riot's permanent player id (survives renames); empty when unknown. Used only to find the
    /// player in a match lobby.
    pub puuid: String,
    pub region: String,
    pub level: u32,
    /// League profile icon id (0 = unknown).
    pub profile_icon_id: u32,
    pub rank_text: String,
    pub peak_text: String,
    pub ranked_games: u32,
    /// Newest first (API order).
    pub matches: Vec<PlayerMatch>,
    /// Ranked (queue 1100) rating history of the matches' set, oldest first.
    pub lp_history: Vec<LpPoint>,
    /// Current rank as MetaTFT's tier+LP number (0 = unranked).
    pub rank_numeric: i32,
    /// (position, players) on the region's ladder, when MetaTFT ranks the player.
    pub server_rank: Option<(u32, u32)>,
    /// Ranked placement counts 1st..8th over the whole current set.
    pub ranked_placements: [u32; 8],
    /// Final ranked rank of earlier sets, newest set first (current set excluded).
    pub past_seasons: Vec<SeasonRank>,
}

/// Final ranked result of one earlier set.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SeasonRank {
    /// "18", "9.5" (MetaTFT's "TFTSet9_2" = Set 9.5).
    pub set_label: String,
    pub rating_text: String,
    pub peak_text: String,
    pub games: u32,
}

/// Aggregates over the latest `SUMMARY_GAMES` matches. Rates are 0..=100.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PlayerSummary {
    pub games: usize,
    pub avg_place: f64,
    pub top4_rate: f64,
    pub win_rate: f64,
}

pub fn summarize(matches: &[PlayerMatch]) -> PlayerSummary {
    let recent = &matches[..matches.len().min(SUMMARY_GAMES)];
    if recent.is_empty() {
        return PlayerSummary::default();
    }
    let n = recent.len() as f64;
    let count = |f: &dyn Fn(u8) -> bool| recent.iter().filter(|m| f(m.placement)).count() as f64;
    PlayerSummary {
        games: recent.len(),
        avg_place: recent.iter().map(|m| m.placement as f64).sum::<f64>() / n,
        top4_rate: count(&|p| (1..=4).contains(&p)) / n * 100.,
        win_rate: count(&|p| p == 1) / n * 100.,
    }
}

/// Splits "Name#TAG" (trimmed, both parts non-empty). Names may contain spaces and `#` is only
/// the separator between name and tag (the last `#` wins).
pub fn split_riot_id(riot_id: &str) -> Result<(String, String)> {
    let (name, tag) = riot_id.trim().rsplit_once('#').ok_or_else(|| anyhow!("Riot ID phải có dạng Tên#TAG"))?;
    let (name, tag) = (name.trim(), tag.trim());
    anyhow::ensure!(!name.is_empty() && !tag.is_empty(), "Riot ID phải có dạng Tên#TAG");
    Ok((name.to_string(), tag.to_string()))
}

/// Request URL with every path segment percent-encoded (spaces, Vietnamese/Korean names).
pub fn profile_url(region: &str, riot_id: &str, set_name: &str) -> Result<reqwest::Url> {
    let (name, tag) = split_riot_id(riot_id)?;
    let region = region.trim().to_uppercase();
    anyhow::ensure!(!region.is_empty(), "Chưa chọn khu vực");
    let mut url = reqwest::Url::parse(PROFILE_API).context("URL không hợp lệ")?;
    url.path_segments_mut().map_err(|_| anyhow!("URL không hợp lệ"))?.extend([region.as_str(), name.as_str(), tag.as_str()]);
    url.query_pairs_mut().append_pair("source", "full_profile").append_pair("tft_set", set_name);
    Ok(url)
}

/// A looked-up profile is reused for this long (auto-load on start, re-searching the same player).
const PROFILE_TTL_MS: u64 = 10 * 60 * 1000;

/// Downloads (or reuses the cached) player and normalizes it. `force` = the user pressed "Tìm":
/// refetched unless fetched in the last 2 minutes. Unknown player → "Không tìm thấy người chơi".
pub fn fetch_profile(region: &str, riot_id: &str, set_name: &str, force: bool) -> Result<PlayerProfile> {
    let url = profile_url(region, riot_id, set_name)?;
    let client = http_client()?;
    let raw: RawProfile = get_cached_json(&client, url.as_str(), PROFILE_TTL_MS, force).map_err(|err| {
        let text = format!("{err:#}");
        if text.contains("HTTP 404") || text.contains("HTTP 400") { anyhow!("Không tìm thấy người chơi") } else { err }
    })?;
    profile_from_raw(raw, region, riot_id, set_name)
}

/// Parses a raw profile response body (used by tests with a fixture); the current set is taken
/// from the newest match.
pub fn parse_profile(json: &str, region: &str, riot_id: &str) -> Result<PlayerProfile> {
    parse_profile_for_set(json, region, riot_id, "")
}

/// `parse_profile` for a known current set ("TFTSet19"); empty = take it from the newest match.
pub fn parse_profile_for_set(json: &str, region: &str, riot_id: &str, set_name: &str) -> Result<PlayerProfile> {
    let raw: RawProfile = serde_json::from_str(json).context("dữ liệu người chơi không đúng định dạng")?;
    profile_from_raw(raw, region, riot_id, set_name)
}

fn profile_from_raw(raw: RawProfile, region: &str, riot_id: &str, set_name: &str) -> Result<PlayerProfile> {
    // An error JSON (no summoner id/riot_id and no ranked/matches) means the player is unknown.
    if raw.summoner.riot_id.is_empty() && raw.matches.is_empty() && raw.ranked.rating_text.is_empty() {
        return Err(anyhow!("Không tìm thấy người chơi"));
    }
    let shown_id = if raw.summoner.riot_id.is_empty() { riot_id.trim().to_string() } else { raw.summoner.riot_id.clone() };
    // The requested set (the API also lists older sets); without one, the newest match's set.
    let set = Some(set_name.trim().to_string()).filter(|s| !s.is_empty()).or_else(|| raw.matches.first().map(|m| m.tft_set.clone()).filter(|s| !s.is_empty()));
    let mut lp_history: Vec<LpPoint> = raw
        .ranked_rating_changes
        .iter()
        .filter(|c| c.queue_id == RANKED_QUEUE && set.as_ref().is_none_or(|s| &c.tft_set_name == s) && !c.rating_text.is_empty())
        .map(|c| LpPoint { games: c.num_games, rating_text: c.rating_text.clone(), rating_numeric: c.rating_numeric, timestamp_ms: parse_utc_ms(&c.created_timestamp).unwrap_or(0) })
        .collect();
    lp_history.sort_by_key(|p| p.games);
    let current_set = set.clone().unwrap_or_default();
    let past_seasons = past_seasons(&raw.rating_history, &current_set);
    let ranked_placements = raw
        .ranked_season_stats
        .get(&RANKED_QUEUE.to_string())
        .map(|s| std::array::from_fn(|i| s.placements.get(i).copied().unwrap_or(0)))
        .unwrap_or_default();
    let server_rank = (raw.server_rank.rank > 0 && raw.server_rank.total > 0).then_some((raw.server_rank.rank, raw.server_rank.total));
    let rank_numeric = raw.ranked.rating_numeric;
    // The current rank is the newest ranked match's "after" only when MetaTFT read it after that
    // match (it refreshes rank and match list separately); unknown read time → still trusted.
    let rank_read_ms = parse_utc_ms(&raw.ranked.timestamp);
    let newest_ranked_ms = raw.matches.iter().find(|m| m.queue_id == RANKED_QUEUE).map(|m| m.match_timestamp).unwrap_or(0);
    let rank_after_newest = if rank_read_ms.is_none_or(|read| read >= newest_ranked_ms) { rank_numeric } else { 0 };
    let mut matches: Vec<PlayerMatch> = Vec::with_capacity(raw.matches.len());
    let ratings_before: Vec<(u32, i32)> = raw.matches.iter().map(|m| (m.queue_id, m.summary.player_rating_numeric)).collect();
    let eliminated_ms: Vec<u64> = raw.matches.iter().map(eliminated_at_ms).collect();
    matches.extend(raw.matches.into_iter().map(PlayerMatch::from));
    let recordings: Vec<RawAppMatchLink> = raw.app_matches.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect();
    link_recordings(&mut matches, &eliminated_ms, &recordings);
    apply_lp_deltas(&mut matches, &ratings_before, rank_after_newest);
    Ok(PlayerProfile {
        rank_numeric,
        server_rank,
        ranked_placements,
        past_seasons,
        lp_history,
        riot_id: shown_id,
        puuid: raw.summoner.puuid,
        region: region.trim().to_uppercase(),
        level: raw.summoner.summoner_level,
        profile_icon_id: raw.summoner.profile_icon_id,
        rank_text: raw.ranked.rating_text,
        peak_text: raw.ranked.peak_rating,
        ranked_games: raw.ranked.num_games,
        matches,
    })
}

/// When the player went out (epoch ms); the match timestamp is the END of the whole game.
fn eliminated_at_ms(m: &RawMatch) -> u64 {
    (m.match_timestamp + (m.summary.time_eliminated.max(0.) * 1000.) as u64).saturating_sub(m.game_duration as u64 * 1000)
}

/// Gives each recording to the match whose elimination time is closest (the lists share no id).
fn link_recordings(matches: &mut [PlayerMatch], eliminated_ms: &[u64], recordings: &[RawAppMatchLink]) {
    for rec in recordings.iter().filter(|r| !r.match_data_url.is_empty()) {
        let distance = |at: &u64| at.abs_diff(rec.created_timestamp);
        let closest = eliminated_ms.iter().enumerate().min_by_key(|(_, at)| distance(at));
        if let Some((i, _)) = closest.filter(|(_, at)| distance(at) <= RECORDING_TOLERANCE_MS) {
            matches[i].timeline_url = rec.match_data_url.clone();
        }
    }
}

/// Fills `rating_after` and `lp_delta` of ranked matches (newest first): each match's rating-after
/// is the next newer ranked match's rating-before, the newest one's is the current rank (when
/// trusted, else unknown). Unknown ratings leave `None`; an implausible jump (missing games,
/// decay) only drops `lp_delta`, the chain continues.
fn apply_lp_deltas(matches: &mut [PlayerMatch], ratings_before: &[(u32, i32)], current: i32) {
    let mut after = (current > 0).then_some(current);
    for (m, &(queue, before)) in matches.iter_mut().zip(ratings_before) {
        if queue != RANKED_QUEUE {
            continue;
        }
        m.rating_after = after;
        if before <= 0 {
            after = None;
            continue;
        }
        m.lp_delta = after.map(|a| a - before).filter(|d| d.abs() <= MAX_LP_DELTA);
        after = Some(before);
    }
}

/// "2026-12-10T08:34:11.996611" (UTC) → epoch ms; `None` when it does not look like that.
fn parse_utc_ms(text: &str) -> Option<u64> {
    let (date, time) = text.trim().split_once('T')?;
    let mut d = date.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, day) = (d.next()??, d.next()??, d.next()??);
    let time = time.trim_end_matches('Z');
    let (hms, frac) = time.split_once('.').unwrap_or((time, "0"));
    let mut t = hms.split(':').map(|p| p.parse::<i64>().ok());
    let (h, min, sec) = (t.next()??, t.next()??, t.next()??);
    if !(1..=12).contains(&m) || !(1..=31).contains(&day) || h > 23 || min > 59 || sec > 60 {
        return None;
    }
    // Days from civil date (Howard Hinnant's algorithm).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let millis: i64 = format!("{:0<3}", &frac[..frac.len().min(3)]).parse().unwrap_or(0);
    u64::try_from(((days * 24 + h) * 60 + min) * 60 * 1000 + sec * 1000 + millis).ok()
}

/// Ranked results of earlier sets, newest first; the current set and empty entries are skipped.
fn past_seasons(history: &std::collections::BTreeMap<String, std::collections::BTreeMap<String, RawRanked>>, current_set: &str) -> Vec<SeasonRank> {
    let mut seasons: Vec<(f64, SeasonRank)> = history
        .iter()
        .filter(|(set, _)| set.as_str() != current_set)
        .filter_map(|(set, queues)| {
            let ranked = queues.get(&RANKED_QUEUE.to_string()).filter(|r| !r.rating_text.is_empty())?;
            let (order, label) = set_order_and_label(set)?;
            Some((order, SeasonRank { set_label: label, rating_text: ranked.rating_text.clone(), peak_text: ranked.peak_rating.clone(), games: ranked.num_games }))
        })
        .collect();
    seasons.sort_by(|a, b| b.0.total_cmp(&a.0));
    seasons.into_iter().map(|(_, s)| s).collect()
}

/// "TFTSet18" → (18.0, "18"); "TFTSet9_2" → (9.5, "9.5"); anything else → `None`.
fn set_order_and_label(set: &str) -> Option<(f64, String)> {
    let rest = set.strip_prefix("TFTSet")?;
    let (number, half) = match rest.split_once('_') {
        Some((n, "2")) => (n, true),
        Some(_) => return None,
        None => (rest, false),
    };
    let n: u32 = number.parse().ok()?;
    Some(if half { (n as f64 + 0.5, format!("{n}.5")) } else { (n as f64, n.to_string()) })
}

/// "TFT17_SpaceGroove_3" → ("TFT17_SpaceGroove", 3); no numeric suffix → tier 0.
fn split_trait(raw: &str) -> (String, u8) {
    match raw.rsplit_once('_') {
        Some((id, tier)) => match tier.parse::<u8>() {
            Ok(t) => (id.to_string(), t),
            Err(_) => (raw.to_string(), 0),
        },
        None => (raw.to_string(), 0),
    }
}

impl From<RawMatch> for PlayerMatch {
    fn from(m: RawMatch) -> Self {
        PlayerMatch {
            placement: m.placement,
            timestamp_ms: m.match_timestamp,
            queue_id: m.queue_id,
            patch: m.patch,
            duration_s: m.game_duration,
            level: m.summary.level,
            last_round: m.summary.last_round,
            tactician: m.summary.little_legend,
            lobby_rating: m.avg_rating,
            units: m
                .summary
                .units
                .into_iter()
                .filter(|u| !u.character_id.is_empty())
                .map(|u| MatchUnit { id: u.character_id, stars: u.tier, items: u.item_names })
                .collect(),
            traits: m.summary.traits.iter().map(|t| split_trait(t)).filter(|(_, tier)| *tier > 0).collect(),
            lp_delta: None,
            rating_after: None,
            match_id: m.riot_match_id,
            detail_url: m.match_data_url,
            timeline_url: String::new(),
        }
    }
}

// ---- remembered last search ----

#[derive(Serialize, Deserialize)]
struct LastSearch {
    region: String,
    riot_id: String,
}

fn last_search_file() -> std::path::PathBuf {
    cache_dir().join("player.json")
}

/// The last successful search as (region, riot id), `None` when missing/corrupt.
pub fn load_last_search() -> Option<(String, String)> {
    let saved: LastSearch = serde_json::from_str(&std::fs::read_to_string(last_search_file()).ok()?).ok()?;
    (!saved.riot_id.is_empty()).then_some((saved.region, saved.riot_id))
}

pub fn save_last_search(region: &str, riot_id: &str) -> Result<()> {
    let dir = cache_dir();
    std::fs::create_dir_all(&dir).with_context(|| format!("không tạo được {}", dir.display()))?;
    let body = serde_json::to_vec(&LastSearch { region: region.to_string(), riot_id: riot_id.to_string() })?;
    std::fs::write(last_search_file(), body).context("không ghi được player.json")
}
