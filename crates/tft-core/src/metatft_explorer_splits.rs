//! Explorer "+1 Traits", "Servers" and "Rank" tabs (MetaTFT's `Explorer-*.js`), one picked at a time:
//! - `extra_traits?<filter><conditions>`: rows `{"extra_traits":"<trait>-<n>"|null,…}` = boards with
//!   n units of that trait above its active breakpoint (emblems, spare units); null = no spare unit.
//! - `server?<filter><conditions>`: rows `{"server":"VN2",…}`.
//! - `rank?<filter without rank><conditions>`: rows `{"rank":"GOLD"|null,…}` (every rank, the rank
//!   filter would hide the split).
//! - `level?<filter><conditions without level>`: rows `{"level":"9",…}` = player level at the end.
//! Server / rank rows are compared with the same endpoint without conditions (one cached GET shared by
//! every query): `popularity` = the query's share of that server's / rank's boards ÷ its overall
//! share (1.0 = as common there as everywhere, 2.0 = twice as common).

use crate::metatft_explorer_query::ExplorerQuery;
use crate::metatft_explorer_result::ExplorerStats;
use serde_json::Value;
use std::borrow::Cow;

/// Which split the page / tool loads.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SplitKind {
    #[default]
    ExtraTraits,
    Server,
    Rank,
    Level,
}

impl SplitKind {
    pub const ALL: [SplitKind; 4] = [SplitKind::ExtraTraits, SplitKind::Level, SplitKind::Server, SplitKind::Rank];

    pub fn endpoint(self) -> &'static str {
        match self {
            SplitKind::ExtraTraits => "extra_traits",
            SplitKind::Server => "server",
            SplitKind::Rank => "rank",
            SplitKind::Level => "level",
        }
    }

    /// Server / rank rows need the no-condition baseline for `popularity`.
    pub fn has_baseline(self) -> bool {
        matches!(self, SplitKind::Server | SplitKind::Rank)
    }

    /// The level split ignores the query's level condition (it would leave a single row).
    pub fn query<'a>(self, query: &'a ExplorerQuery) -> Cow<'a, ExplorerQuery> {
        match self {
            SplitKind::Level if query.level.is_some() => Cow::Owned(ExplorerQuery { level: None, ..query.clone() }),
            _ => Cow::Borrowed(query),
        }
    }

    /// Average the rows are compared with: the query's own, or the rows' games-weighted one when
    /// the split drops a filter the query has (rank: every rank, level: every level).
    pub fn reference_avg(self, rows: &[SplitRow], query_avg: f64) -> f64 {
        match self {
            SplitKind::Rank | SplitKind::Level => rows_avg_place(rows).unwrap_or(query_avg),
            _ => query_avg,
        }
    }

    /// The rank split ignores the rank filter (it is the thing being split).
    pub fn all_ranks(self) -> bool {
        self == SplitKind::Rank
    }

    pub fn from_key(key: &str) -> Option<SplitKind> {
        SplitKind::ALL.into_iter().find(|k| k.endpoint() == key)
    }
}

/// Low to high; unknown rank last.
pub const RANK_ORDER: [&str; 10] = ["IRON", "BRONZE", "SILVER", "GOLD", "PLATINUM", "EMERALD", "DIAMOND", "MASTER", "GRANDMASTER", "CHALLENGER"];
const MIN_ROW_GAMES: u64 = 20;
const MIN_EXTRA_SHARE: f64 = 0.001;

/// One line of a split. `key`: server id, rank name ("UNKNOWN" for null), level or `<trait>` (`None` =
/// no spare trait unit) with `extra` spare units.
#[derive(Debug, Clone, PartialEq)]
pub struct SplitRow {
    pub key: Option<String>,
    pub extra: u8,
    pub stats: ExplorerStats,
    /// Share of the query's boards (0..1).
    pub share: f64,
    /// Server / rank only: how much more common the query is there than overall.
    pub popularity: Option<f64>,
}

fn rows<'a>(value: &'a Value, key: &'a str) -> impl Iterator<Item = (Option<&'a str>, ExplorerStats)> + 'a {
    value.get("data").and_then(Value::as_array).into_iter().flatten().filter_map(move |row| {
        let counts: Vec<u64> = row.get("placement_count")?.as_array()?.iter().map(|n| n.as_u64().unwrap_or(0)).collect();
        Some((row.get(key).and_then(Value::as_str), ExplorerStats::from_counts(&counts)))
    })
}

/// Reference average of a split's rows (games-weighted): the rank split covers every rank, so its
/// rows are compared with this rather than the query's (rank-filtered) average.
pub fn rows_avg_place(rows: &[SplitRow]) -> Option<f64> {
    let games: u64 = rows.iter().map(|r| r.stats.games).sum();
    (games > 0).then(|| rows.iter().map(|r| r.stats.avg_place * r.stats.games as f64).sum::<f64>() / games as f64)
}

/// `extra_traits` response → "+1 / +2 <trait>" rows and the "no spare unit" row, most played first.
pub fn parse_extra_traits(value: &Value, total_games: u64) -> Vec<SplitRow> {
    let min = MIN_ROW_GAMES.max((total_games as f64 * MIN_EXTRA_SHARE) as u64);
    let mut out: Vec<SplitRow> = rows(value, "extra_traits")
        .filter(|(_, s)| s.games >= min)
        .filter_map(|(key, stats)| {
            let (key, extra) = match key {
                Some(raw) => {
                    let (id, n) = raw.rsplit_once('-')?;
                    (Some(id.to_string()), n.parse().ok()?)
                }
                None => (None, 0),
            };
            Some(SplitRow { key, extra, stats, share: stats.games as f64 / total_games.max(1) as f64, popularity: None })
        })
        .collect();
    out.sort_by_key(|r| std::cmp::Reverse(r.stats.games));
    out
}

/// `server` / `rank` / `level` response (+ the same endpoint without conditions) → rows with
/// popularity. Servers: most played first; ranks: Iron → Challenger, unknown last; levels: low to high.
pub fn parse_group_split(value: &Value, baseline: Option<&Value>, kind: SplitKind) -> Vec<SplitRow> {
    let key = kind.endpoint();
    let named = |k: Option<&str>| k.map(str::to_string).unwrap_or_else(|| "UNKNOWN".into());
    let base: Vec<(String, u64)> = baseline.map(|b| rows(b, key).map(|(k, s)| (named(k), s.games)).collect()).unwrap_or_default();
    let base_total: u64 = base.iter().map(|b| b.1).sum();
    let all: Vec<(String, ExplorerStats)> = rows(value, key).map(|(k, s)| (named(k), s)).collect();
    let total: u64 = all.iter().map(|r| r.1.games).sum();
    let mut out: Vec<SplitRow> = all
        .into_iter()
        .filter(|(_, s)| s.games >= MIN_ROW_GAMES)
        .map(|(k, stats)| {
            let popularity = base.iter().find(|b| b.0 == k).filter(|b| b.1 > 0 && base_total > 0 && total > 0).map(|b| {
                let here = stats.games as f64 / b.1 as f64;
                let overall = total as f64 / base_total as f64;
                here / overall
            });
            SplitRow { key: Some(k), extra: 0, stats, share: stats.games as f64 / total.max(1) as f64, popularity }
        })
        .collect();
    match kind {
        SplitKind::Rank => out.sort_by_key(|r| RANK_ORDER.iter().position(|x| Some(*x) == r.key.as_deref()).unwrap_or(RANK_ORDER.len())),
        SplitKind::Level => out.sort_by_key(|r| r.key.as_deref().and_then(|k| k.parse::<u8>().ok()).unwrap_or(u8::MAX)),
        _ => out.sort_by_key(|r| std::cmp::Reverse(r.stats.games)),
    }
    out
}
