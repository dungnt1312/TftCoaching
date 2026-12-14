//! Explorer "Builds" and "Comps" tables, parsed from `tft-explorer-api` like MetaTFT's own
//! Explorer tabs (found in its `Explorer-*.js` chunk):
//! - `unit_builds/<unit>?<filter><conditions>`: full item sets of one unit, rows
//!   `{"unit_builds":"<unit>&<item>|<item>|<item>","placement_count":[..8]}`. The unit must be a
//!   condition of the query (HTTP 500 otherwise).
//! - `exact_units_traits2?<filter><conditions>&num_unit_slots=<n>`: exact boards of `n` units, rows
//!   `{"units_traits":"<unit>&<unit>…|<trait>_<tier>&…","placement_count":[..8],"avg_unit_<i>_tier":…}`
//!   (tier = 1-based breakpoint index). Works with an empty query too.
//! Both lists are "what people actually play", so they are sorted by games, most played first.

use crate::metatft_explorer_result::ExplorerStats;
use serde_json::Value;

/// Board sizes MetaTFT offers on its Comps tab; 8 is its default.
pub const COMP_SIZES: [u8; 6] = [6, 7, 8, 9, 10, 11];
pub const DEFAULT_COMP_SIZE: u8 = 8;
/// Exact comps / builds split the query's games thinly: keep rows from 0.1% of them (min 20).
const MIN_ROW_SHARE: f64 = 0.001;
const MIN_ROW_GAMES: u64 = 20;
const MAX_BUILDS: usize = 150;
const MAX_COMPS: usize = 100;

/// One item set of the builds unit (1-3 items, as recorded at the end of the game).
#[derive(Debug, Clone, PartialEq)]
pub struct BuildRow {
    pub items: Vec<String>,
    pub stats: ExplorerStats,
}

/// One exact board: its units and active traits (`(trait id, 1-based breakpoint index)`).
#[derive(Debug, Clone, PartialEq)]
pub struct ExactCompRow {
    pub units: Vec<String>,
    pub traits: Vec<(String, u8)>,
    pub stats: ExplorerStats,
}

fn min_games(total_games: u64) -> u64 {
    MIN_ROW_GAMES.max((total_games as f64 * MIN_ROW_SHARE) as u64)
}

/// `(key value, stats)` of every row with a string key and enough games.
fn keyed_rows<'a>(value: &'a Value, key: &'a str, total_games: u64) -> impl Iterator<Item = (&'a str, ExplorerStats)> + 'a {
    let min = min_games(total_games);
    value.get("data").and_then(Value::as_array).into_iter().flatten().filter_map(move |row| {
        let raw = row.get(key)?.as_str()?;
        let counts: Vec<u64> = row.get("placement_count")?.as_array()?.iter().map(|n| n.as_u64().unwrap_or(0)).collect();
        let stats = ExplorerStats::from_counts(&counts);
        (stats.games >= min).then_some((raw, stats))
    })
}

fn most_played<T>(mut rows: Vec<T>, games: impl Fn(&T) -> u64, max: usize) -> Vec<T> {
    rows.sort_by_key(|r| std::cmp::Reverse(games(r)));
    rows.truncate(max);
    rows
}

/// `unit_builds/<unit>` response → the unit's item sets, most played first.
pub fn parse_unit_builds(value: &Value, unit: &str, total_games: u64) -> Vec<BuildRow> {
    let prefix = format!("{unit}&");
    let rows = keyed_rows(value, "unit_builds", total_games)
        .filter_map(|(raw, stats)| {
            let items: Vec<String> = raw.strip_prefix(prefix.as_str())?.split('|').filter(|i| !i.is_empty()).map(str::to_string).collect();
            (!items.is_empty()).then_some(BuildRow { items, stats })
        })
        .collect();
    most_played(rows, |r: &BuildRow| r.stats.games, MAX_BUILDS)
}

/// `exact_units_traits2` response → exact boards, most played first.
pub fn parse_exact_comps(value: &Value, total_games: u64) -> Vec<ExactCompRow> {
    let rows = keyed_rows(value, "units_traits", total_games)
        .filter_map(|(raw, stats)| {
            let (units, traits) = raw.split_once('|').unwrap_or((raw, ""));
            let units: Vec<String> = units.split('&').filter(|u| !u.is_empty()).map(str::to_string).collect();
            let traits = traits.split('&').filter_map(|t| t.rsplit_once('_').and_then(|(id, n)| Some((id.to_string(), n.parse().ok()?)))).collect();
            (!units.is_empty()).then_some(ExactCompRow { units, traits, stats })
        })
        .collect();
    most_played(rows, |r: &ExactCompRow| r.stats.games, MAX_COMPS)
}
