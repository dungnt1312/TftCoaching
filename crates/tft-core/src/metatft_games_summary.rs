//! Games played per queue and the patches seen in the last 7 days, from `tft-stat-api/games?days=7`
//! (feeds the "Chế độ" counts, the "Patch" picker and the game counts shown next to every patch /
//! day / rank choice of the comps filter row, like MetaTFT's menus).

use crate::http_json_cache::get_cached_json;
use crate::meta_stats_filter::{Queue, Rank, RankSet};
use anyhow::Result;
use serde::Deserialize;
use std::collections::BTreeMap;

const GAMES_URL: &str = "https://api-hc.metatft.com/tft-stat-api/games?days=7";
const TTL_GAMES_MS: u64 = 60 * 60 * 1000;
/// Patches with fewer games than this are noise (PBE leftovers, early rollouts).
const MIN_PATCH_GAMES: u64 = 100_000;

#[derive(Debug, Default, Deserialize)]
struct RawGames {
    #[serde(default)]
    games: Vec<RawGameRow>,
}

#[derive(Debug, Deserialize)]
struct RawGameRow {
    /// 0 = today, 6 = six days ago.
    #[serde(default)]
    day: u8,
    /// `[server, rank, queue id]`.
    #[serde(default)]
    srq: Vec<String>,
    /// `[major.minor, b-version]`, e.g. `["19.1", "c"]`.
    #[serde(default)]
    patch: Vec<String>,
    #[serde(default)]
    count: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GamesSummary {
    /// Games of the last 7 days per queue.
    pub queue_games: BTreeMap<u32, u64>,
    /// Patch names like "19.1c", newest first (b-patches included).
    pub patches: Vec<String>,
    /// Every row (queue, patch, day, rank), for the per-choice counts.
    pub rows: Vec<GameRow>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameRow {
    pub queue: u32,
    /// "19.1c".
    pub patch: String,
    pub day: u8,
    pub rank: Option<Rank>,
    pub count: u64,
}

/// What to count; `None` = any.
#[derive(Debug, Clone, Copy, Default)]
pub struct GamesQuery<'a> {
    pub queue: Option<u32>,
    pub patch: Option<&'a str>,
    /// Games of the last `days` days.
    pub days: Option<u8>,
    pub ranks: Option<RankSet>,
}

impl GamesSummary {
    pub fn games(&self, queue: Queue) -> Option<u64> {
        self.queue_games.get(&queue.id()).copied()
    }

    /// Games matching every given part of `q`.
    pub fn count(&self, q: GamesQuery) -> u64 {
        self.rows
            .iter()
            .filter(|r| q.queue.is_none_or(|v| r.queue == v))
            .filter(|r| q.patch.is_none_or(|p| r.patch == p))
            .filter(|r| q.days.is_none_or(|d| r.day < d))
            .filter(|r| q.ranks.is_none_or(|set| r.rank.is_some_and(|rank| set.contains(rank))))
            .map(|r| r.count)
            .sum()
    }
}

fn parse(raw: RawGames) -> GamesSummary {
    let mut summary = GamesSummary::default();
    let mut by_patch: BTreeMap<(String, String), u64> = BTreeMap::new();
    for row in raw.games {
        if let Some(queue) = row.srq.get(2).and_then(|q| q.parse::<u32>().ok()) {
            *summary.queue_games.entry(queue).or_default() += row.count;
            if let [major, b] = row.patch.as_slice() {
                let rank = row.srq.get(1).and_then(|r| Rank::from_api(r));
                summary.rows.push(GameRow { queue, patch: format!("{major}{b}"), day: row.day, rank, count: row.count });
            }
            // Only the two queues the app offers define which patches count.
            if Queue::ALL.iter().any(|q| q.id() == queue) {
                if let [major, b] = row.patch.as_slice() {
                    *by_patch.entry((major.clone(), b.clone())).or_default() += row.count;
                }
            }
        }
    }
    let mut patches: Vec<(String, String)> = by_patch.into_iter().filter(|((_, b), n)| !b.is_empty() && *n >= MIN_PATCH_GAMES).map(|(k, _)| k).collect();
    // Numeric order of "19.1" vs "19.10", then the b-letter.
    let key = |(v, b): &(String, String)| {
        let mut nums = v.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
        (nums.next().unwrap_or(0), nums.next().unwrap_or(0), b.clone())
    };
    patches.sort_by_key(|p| std::cmp::Reverse(key(p)));
    summary.patches = patches.into_iter().map(|(v, b)| format!("{v}{b}")).collect();
    summary
}

/// Blocking; call off the UI thread.
pub fn fetch_games_summary(force: bool) -> Result<GamesSummary> {
    let client = crate::metatft_client::http_client()?;
    Ok(parse(get_cached_json::<RawGames>(&client, GAMES_URL, TTL_GAMES_MS, force)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_queues_and_lists_b_patches_newest_first() {
        let raw: RawGames = serde_json::from_str(
            r#"{"games":[
              {"day":0,"srq":["BR1","GOLD","1100"],"patch":["19.1","b"],"count":900000},
              {"day":0,"srq":["EUW1","GOLD","1100"],"patch":["19.1","c"],"count":500000},
              {"day":0,"srq":["EUW1","GOLD","1160"],"patch":["19.1","c"],"count":30},
              {"day":0,"srq":["EUW1","GOLD","1090"],"patch":["18.7","a"],"count":9999999},
              {"day":0,"srq":["EUW1","GOLD","1100"],"patch":["19.2",""],"count":9999999}]}"#,
        )
        .unwrap();
        let s = parse(raw);
        assert_eq!(s.games(Queue::Ranked), Some(1_400_000 + 9_999_999));
        assert_eq!(s.games(Queue::DoubleUp), Some(30));
        assert_eq!(s.patches, vec!["19.1c", "19.1b"]);
    }

    #[test]
    fn counts_by_queue_patch_days_and_ranks() {
        let raw: RawGames = serde_json::from_str(
            r#"{"games":[
              {"day":0,"srq":["VN2","GOLD","1100"],"patch":["19.1","c"],"count":10},
              {"day":2,"srq":["VN2","PLATINUM","1100"],"patch":["19.1","c"],"count":20},
              {"day":5,"srq":["KR","DIAMOND","1100"],"patch":["19.1","b"],"count":40},
              {"day":1,"srq":["KR","RANKUNKNOWN","1100"],"patch":["19.1","c"],"count":80},
              {"day":0,"srq":["KR","GOLD","1160"],"patch":["19.1","c"],"count":160}]}"#,
        )
        .unwrap();
        let s = parse(raw);
        let ranked = GamesQuery { queue: Some(1100), ..Default::default() };
        assert_eq!(s.count(ranked), 150);
        assert_eq!(s.count(GamesQuery { patch: Some("19.1c"), ..ranked }), 110);
        assert_eq!(s.count(GamesQuery { days: Some(2), ..ranked }), 90, "days 0 and 1");
        assert_eq!(s.count(GamesQuery { ranks: Some(RankSet::default()), ..ranked }), 60, "Platinum+");
        assert_eq!(s.count(GamesQuery { ranks: Some(RankSet::from_floor(Rank::Challenger).toggled(Rank::Unknown)), ..ranked }), 80);
    }
}
