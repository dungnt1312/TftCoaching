//! Lenient parsing of `tft-explorer-api` responses (`compact=true&formatnoarray=true`): every
//! endpoint answers `{"data":[{"<key>":id|null,"placement_count":[n1..n8]}…]}`; `total` has one
//! row without a key. Unknown / malformed rows are skipped rather than failing the whole page.

use crate::meta_snapshot::MetaComp;
use crate::metatft_explorer_builds_comps::{BuildRow, ExactCompRow};
use crate::metatft_explorer_splits::{SplitKind, SplitRow};
use serde_json::Value;

/// Rows with fewer games than this share of the query's games are noise and dropped.
const MIN_ROW_SHARE: f64 = 0.005;
const MIN_ROW_GAMES: u64 = 20;

/// Games a row needs before its numbers mean something for a query of `total_games`.
pub fn noise_floor(total_games: u64) -> u64 {
    MIN_ROW_GAMES.max((total_games as f64 * MIN_ROW_SHARE) as u64)
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ExplorerStats {
    pub games: u64,
    pub avg_place: f64,
    /// 0..1
    pub top4: f64,
    /// 0..1
    pub win: f64,
    /// Boards that finished 1st..8th.
    pub placements: [u64; 8],
}

impl ExplorerStats {
    /// From the API's `placement_count` (1st..8th). Short arrays are zero-padded.
    pub fn from_counts(counts: &[u64]) -> Self {
        let mut placements = [0u64; 8];
        for (slot, n) in placements.iter_mut().zip(counts) {
            *slot = *n;
        }
        let games: u64 = placements.iter().sum();
        if games == 0 {
            return Self { placements, ..Self::default() };
        }
        let g = games as f64;
        let weighted: f64 = placements.iter().enumerate().map(|(i, n)| (i + 1) as f64 * *n as f64).sum();
        Self { games, avg_place: weighted / g, top4: placements[..4].iter().sum::<u64>() as f64 / g, win: placements[0] as f64 / g, placements }
    }

    /// Sum of several rows (the reference of a split whose rows cover more than the query).
    pub fn sum<'a>(rows: impl IntoIterator<Item = &'a ExplorerStats>) -> Self {
        let mut counts = [0u64; 8];
        for row in rows {
            counts.iter_mut().zip(row.placements).for_each(|(slot, n)| *slot += n);
        }
        Self::from_counts(&counts)
    }

    /// MetaTFT's "Place Change": average of these boards minus the average of `total`'s OTHER boards
    /// (with vs without). `None` when there are no other boards to compare with.
    pub fn change_vs_rest(&self, total: &ExplorerStats) -> Option<f64> {
        let mut rest = [0u64; 8];
        for (slot, (all, own)) in rest.iter_mut().zip(total.placements.iter().zip(self.placements)) {
            *slot = all.saturating_sub(own);
        }
        let rest = ExplorerStats::from_counts(&rest);
        (self.games > 0 && rest.games > 0).then(|| self.avg_place - rest.avg_place)
    }
}

/// One line of a breakdown table: a unit / item (`tier` 0) or a trait at an exact tier.
#[derive(Debug, Clone, PartialEq)]
pub struct BreakdownRow {
    pub id: String,
    pub tier: u8,
    pub stats: ExplorerStats,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BoardUnit {
    pub id: String,
    pub star: u8,
    pub items: Vec<String>,
}

/// One recent board that matches the query (the API's `recent_matches`; player names are dropped).
#[derive(Debug, Clone, PartialEq)]
pub struct ExplorerBoard {
    pub placement: u8,
    pub level: u8,
    pub units: Vec<BoardUnit>,
    pub traits: Vec<(String, u8)>,
}

#[derive(Debug, Clone, Default)]
pub struct ExplorerResult {
    pub stats: ExplorerStats,
    /// Games in the rank / days filter before any condition (None when MetaTFT does not say).
    pub sample_games: Option<u64>,
    pub units: Vec<BreakdownRow>,
    /// Items on the board, or only on `items_on` when the query has a unit.
    pub items: Vec<BreakdownRow>,
    pub items_on: Option<String>,
    pub traits: Vec<BreakdownRow>,
    /// Item sets of `items_on` (empty without a unit in the query).
    pub builds: Vec<BuildRow>,
    /// Exact boards of `comp_size` units.
    pub exact_comps: Vec<ExactCompRow>,
    pub comp_size: u8,
    /// Rows of the one split asked for (`split`).
    pub split: SplitKind,
    pub splits: Vec<SplitRow>,
    pub boards: Vec<ExplorerBoard>,
    /// MetaTFT widened the rank filter because the sample was too small.
    pub filter_adjusted: bool,
    /// Tables that failed to load (the headline stats still show).
    pub missing: Vec<&'static str>,
}

fn rows(value: &Value) -> &[Value] {
    value.get("data").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
}

fn counts(row: &Value) -> Vec<u64> {
    row.get("placement_count").and_then(Value::as_array).map(|a| a.iter().map(|n| n.as_u64().unwrap_or(0)).collect()).unwrap_or_default()
}

/// `total` response → overall stats + whether MetaTFT adjusted the rank filter.
pub fn parse_total(value: &Value) -> Option<(ExplorerStats, bool)> {
    let first = rows(value).first()?;
    let adjusted = value.pointer("/filter_adjustment/override_applied").and_then(Value::as_bool).unwrap_or(false);
    Some((ExplorerStats::from_counts(&counts(first)), adjusted))
}

/// `total` response → games of the rank / days filter without the query's conditions.
pub fn parse_sample_games(value: &Value) -> Option<u64> {
    value.pointer("/filter_adjustment/sample_size").and_then(Value::as_u64).filter(|n| *n > 0)
}

/// `units_unique` / `items_unique` / `traits` response. `key` = the id field of a row. Units and
/// items keep only the "at least 1 copy" rows (`<id>-1`); traits split `<id>_<tier>`. Rows below
/// the sample threshold are dropped; best average placement first.
pub fn parse_breakdown(value: &Value, key: &str, total_games: u64) -> Vec<BreakdownRow> {
    let min_games = noise_floor(total_games);
    let is_trait = key == "traits";
    let mut out: Vec<BreakdownRow> = rows(value)
        .iter()
        .filter_map(|row| {
            let raw = row.get(key)?.as_str()?;
            let (id, n) = raw.rsplit_once(if is_trait { '_' } else { '-' })?;
            let n: u8 = n.parse().ok()?;
            if !is_trait && n != 1 {
                return None;
            }
            let stats = ExplorerStats::from_counts(&counts(row));
            (stats.games >= min_games).then(|| BreakdownRow { id: id.to_string(), tier: if is_trait { n } else { 0 }, stats })
        })
        .collect();
    out.sort_by(|a, b| a.stats.avg_place.total_cmp(&b.stats.avg_place));
    out
}

/// `unit_items_unique` response (`<unit>-1&<item>-1` rows): the items held by `unit`, best first.
pub fn parse_unit_items(value: &Value, unit: &str, total_games: u64) -> Vec<BreakdownRow> {
    let min_games = noise_floor(total_games);
    let prefix = format!("{unit}-1&");
    let mut out: Vec<BreakdownRow> = rows(value)
        .iter()
        .filter_map(|row| {
            let item = row.get("unit_items_unique")?.as_str()?.strip_prefix(prefix.as_str())?.strip_suffix("-1")?;
            let stats = ExplorerStats::from_counts(&counts(row));
            (stats.games >= min_games).then(|| BreakdownRow { id: item.to_string(), tier: 0, stats })
        })
        .collect();
    out.sort_by(|a, b| a.stats.avg_place.total_cmp(&b.stats.avg_place));
    out
}

/// `recent_matches` response → boards (placement, level, units with star + items, trait tiers).
pub fn parse_boards(value: &Value) -> Vec<ExplorerBoard> {
    rows(value).iter().filter_map(parse_board).collect()
}

fn parse_board(row: &Value) -> Option<ExplorerBoard> {
    let placement = row.get("placement")?.as_u64()? as u8;
    let level = match row.get("level")? {
        Value::String(s) => s.parse().ok()?,
        other => other.as_u64()? as u8,
    };
    let strings = |key: &str| -> Vec<&str> { row.get(key).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default() };
    // "DA_Jhin19&DA_InfinityEdge|DA_LastWhisper" → (unit, items)
    let builds: Vec<(&str, Vec<String>)> = strings("unit_buildNames")
        .iter()
        .filter_map(|b| b.split_once('&'))
        .map(|(unit, items)| (unit, items.split('|').filter(|i| !i.is_empty()).map(str::to_string).collect()))
        .collect();
    // "DA_Jhin19_2_3" → unit, star 2, 3 items
    let units = strings("unit_tier_numitems")
        .iter()
        .filter_map(|u| {
            let mut parts = u.rsplitn(3, '_');
            let (_items, star, id) = (parts.next()?, parts.next()?.parse::<u8>().ok()?, parts.next()?);
            let items = builds.iter().find(|(unit, _)| *unit == id).map(|(_, i)| i.clone()).unwrap_or_default();
            Some(BoardUnit { id: id.to_string(), star, items })
        })
        .collect();
    let traits = strings("traits").iter().filter_map(|t| t.rsplit_once('_').and_then(|(id, n)| Some((id.to_string(), n.parse().ok()?)))).collect();
    Some(ExplorerBoard { placement, level, units, traits })
}

/// Meta comp a board belongs to, with how many sample boards fall into it.
#[derive(Debug, Clone, PartialEq)]
pub struct CompShare {
    pub comp_id: String,
    pub boards: usize,
    pub avg_place: f64,
}

/// Groups boards by the meta comp sharing most units (at least 60% of the comp's units, and at
/// least 4 units); boards matching nothing are left out. Most boards first.
pub fn comps_of_boards(boards: &[ExplorerBoard], comps: &[MetaComp]) -> Vec<CompShare> {
    let mut tally: Vec<(usize, usize, u32)> = Vec::new(); // (comp index, boards, placement sum)
    for board in boards {
        let best = comps
            .iter()
            .enumerate()
            .filter(|(_, c)| !c.units.is_empty())
            .map(|(i, c)| (i, c.units.iter().filter(|u| board.units.iter().any(|b| &b.id == *u)).count(), c.units.len()))
            .filter(|&(_, shared, len)| shared >= 4.min(len) && shared as f64 >= 0.6 * len as f64)
            .max_by(|a, b| (a.1 as f64 / a.2 as f64).total_cmp(&(b.1 as f64 / b.2 as f64)));
        let Some((index, ..)) = best else { continue };
        match tally.iter_mut().find(|t| t.0 == index) {
            Some(t) => (t.1, t.2) = (t.1 + 1, t.2 + board.placement as u32),
            None => tally.push((index, 1, board.placement as u32)),
        }
    }
    tally.sort_by(|a, b| b.1.cmp(&a.1));
    tally.into_iter().map(|(i, n, sum)| CompShare { comp_id: comps[i].id.clone(), boards: n, avg_place: sum as f64 / n as f64 }).collect()
}
