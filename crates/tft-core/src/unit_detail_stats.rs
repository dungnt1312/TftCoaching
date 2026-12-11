//! Numbers of the shared champion detail view ("MetaTFT unit page"): turns the two raw
//! `unit_detail_*` answers into star / item-count distributions, the positioning hint, change vs
//! the previous patch, and tiered, scored item / build rows.
//!
//! The scoring mirrors what the MetaTFT page computes in its own JavaScript (so ours reads the
//! same): `place_change` = (avg place + 1.282 · standard error) − avg place of the unit's *other*
//! games (lower = better, shown +/-), tier letter from a play-rate-weighted score.
//! Pure functions, unit-tested against trimmed real responses.

use crate::unit_detail_raw::{RawDate, RawGames, RawOverall, UnitDetailRaw};
use std::collections::HashMap;

/// Hexes per board row; cells are numbered from the back row (1-7) to the front row (22-28).
const CELLS_PER_ROW: u8 = 7;
/// Score needed for the S tier; lower tiers are fixed steps below.
const TIER_S: f64 = 0.35;
const TIER_STEPS: [(f64, char); 3] = [(0.25, 'A'), (0.15, 'B'), (0.05, 'C')];
/// One day of a patch with fewer games than this is too noisy to compare against.
const MIN_COMPARE_GAMES: u64 = 10_000;

/// What the page filters on (MetaTFT defaults: any star, 3-item units, artifacts included).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitDetailQuery {
    /// Star levels kept (empty = all).
    pub stars: Vec<u8>,
    /// Items the unit holds (0 = any).
    pub num_items: u8,
    pub artifacts: bool,
}

impl Default for UnitDetailQuery {
    fn default() -> Self {
        Self { stars: Vec::new(), num_items: 3, artifacts: true }
    }
}

/// Share of the unit's games at one star level / item count, with the average placement there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShareRow {
    /// Star level (1-4) or number of items (0-3).
    pub key: u8,
    pub games: u64,
    /// 0..1
    pub share: f64,
    pub avg_place: f64,
}

/// One single item (`items` has one entry) or one 3-item build.
#[derive(Debug, Clone, PartialEq)]
pub struct ScoredRow {
    pub items: Vec<String>,
    pub games: u64,
    /// 0..1 of the unit's games under the current filter.
    pub share: f64,
    pub avg_place: f64,
    /// Lower is better; shown with an explicit sign.
    pub place_change: f64,
    /// 0..1
    pub win: f64,
    pub top4: f64,
    pub tier: char,
    pub score: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PositionHint {
    Back,
    BackMiddle,
    FrontMiddle,
    Front,
    Undetermined,
}

/// Change against the previous patch's latest day.
#[derive(Debug, Clone, PartialEq)]
pub struct PatchDelta {
    /// "19.1b".
    pub vs_patch: String,
    /// Avg place now − before (negative = better).
    pub avg_place: f64,
    pub pick_rate: f64,
}

/// One (day, patch) point for the trend list; oldest first.
#[derive(Debug, Clone, PartialEq)]
pub struct TrendPoint {
    pub day: u32,
    pub patch: String,
    pub games: u64,
    pub avg_place: f64,
    pub pick_rate: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct UnitDetailData {
    pub games: u64,
    /// Over every game of the unit (any star / items).
    pub avg_place: f64,
    /// Copies per board-game (MetaTFT's "pick rate", e.g. 0.31); None without data.
    pub pick_rate: Option<f64>,
    pub delta: Option<PatchDelta>,
    pub stars: Vec<ShareRow>,
    pub num_items: Vec<ShareRow>,
    /// (cell 1-28, boards), most used first.
    pub cells: Vec<(u8, u64)>,
    pub position: Option<PositionHint>,
    /// Best first.
    pub builds: Vec<ScoredRow>,
    pub items: Vec<ScoredRow>,
    pub trend: Vec<TrendPoint>,
}

pub(crate) fn sum_places(p: &[u64; 8]) -> u64 {
    p.iter().sum()
}

pub(crate) fn avg_of(p: &[u64; 8]) -> f64 {
    let n = sum_places(p);
    if n == 0 { 0. } else { p.iter().enumerate().map(|(i, c)| (i + 1) as f64 * *c as f64).sum::<f64>() / n as f64 }
}

/// `-1` suffix = first copy of the item; `None` for later copies.
fn first_copy(name: &str) -> Option<&str> {
    match name.rsplit_once('-') {
        Some((base, n)) if n.parse::<u32>().is_ok() => (n == "1").then_some(base),
        _ => Some(name),
    }
}

/// (avg place, change). `base_avg` / `base_games` describe all games of the filter, `weight` how
/// many of them count against the "rest" estimate.
fn place_change(places: &[u64; 8], base_avg: f64, base_games: f64, weight: f64) -> (f64, f64) {
    let n = sum_places(places) as f64;
    let avg = avg_of(places);
    let var: f64 = places.iter().enumerate().map(|(i, c)| *c as f64 * (i as f64 + 1. - avg).powi(2)).sum::<f64>() / n;
    let upper = avg + 1.282 * (var / n).sqrt();
    let rest = if (base_games - weight).abs() < f64::EPSILON { base_avg } else { (base_avg * base_games - avg * weight) / (base_games - weight) };
    (avg, upper - rest)
}

/// Letters from scores; when fewer than 3 rows reach S the scores are scaled so the 3rd does.
fn assign_tiers(rows: &mut [ScoredRow]) {
    let mut scores: Vec<f64> = rows.iter().map(|r| r.score).collect();
    scores.sort_by(|a, b| b.total_cmp(a));
    let Some(&top) = scores.first() else { return };
    let third = scores[scores.len().min(3) - 1];
    if scores.iter().filter(|s| **s >= TIER_S).count() < 3 && third > 0. && top > 0. {
        let k = TIER_S / third;
        rows.iter_mut().for_each(|r| r.score *= k);
    }
    for r in rows.iter_mut() {
        r.tier = if r.score >= TIER_S { 'S' } else { TIER_STEPS.iter().find(|(min, _)| r.score >= *min).map_or('D', |(_, c)| *c) };
    }
}

/// Distribution by star (`by_star`) or by item count over the unit's `levels` rows.
fn distribution(raw: &RawOverall, by_star: bool) -> Vec<ShareRow> {
    let mut acc: HashMap<u8, (u64, f64)> = HashMap::new();
    let mut total = 0u64;
    for l in &raw.levels {
        let (Some(&star), Some(&items)) = (l.lvl_items.first(), l.lvl_items.get(1)) else { continue };
        let n = sum_places(&l.places);
        total += n;
        if star > 4 {
            continue;
        }
        let e = acc.entry(if by_star { star } else { items }).or_default();
        e.0 += n;
        e.1 += l.places.iter().enumerate().map(|(i, c)| (i + 1) as f64 * *c as f64).sum::<f64>();
    }
    let mut rows: Vec<ShareRow> =
        acc.into_iter().filter(|(_, (n, _))| *n > 0).map(|(key, (n, sum))| ShareRow { key, games: n, share: n as f64 / total as f64, avg_place: sum / n as f64 }).collect();
    rows.sort_by_key(|r| r.key);
    rows
}

/// Most used cells and the row the unit mostly stands in (2 of its 3 top cells in the same band).
fn positions(raw: &RawOverall) -> (Vec<(u8, u64)>, Option<PositionHint>) {
    let mut cells: Vec<(u8, u64)> =
        raw.position.iter().filter_map(|p| Some((p.position.strip_prefix("cell_")?.parse::<u8>().ok()?, p.count))).filter(|(c, n)| *c >= 1 && *n > 0).collect();
    cells.sort_by(|a, b| b.1.cmp(&a.1));
    if cells.is_empty() {
        return (cells, None);
    }
    let mut bands = [0usize; 4];
    for (cell, _) in cells.iter().take(3) {
        bands[((cell - 1) / CELLS_PER_ROW).min(3) as usize] += 1;
    }
    let half = cells.len().min(3) as f64 / 2.;
    let hint = [PositionHint::Back, PositionHint::BackMiddle, PositionHint::FrontMiddle, PositionHint::Front]
        .into_iter()
        .zip(bands)
        .find(|(_, n)| *n as f64 > half)
        .map_or(PositionHint::Undetermined, |(h, _)| h);
    (cells, Some(hint))
}

/// Trend points and the change of the newest patch's latest day against the previous patch.
/// Units count 8 boards per game (pick rate = copies per game).
fn trend_and_delta(raw: &RawOverall) -> (Vec<TrendPoint>, Option<f64>, Option<PatchDelta>) {
    let (trend, now, delta) = trend_and_delta_of(&raw.dates, &raw.games, 8.);
    (trend, now.map(|(_, pick)| pick), delta)
}

/// Shared by the unit and item pages: `per_game` scales `appearances / games` into the pick rate
/// MetaTFT prints (8 for units, 1 for items). Returns (trend, oldest day first; (avg place, pick
/// rate) of the newest patch's latest day; change vs the previous patch).
pub(crate) fn trend_and_delta_of(dates: &[RawDate], games: &[RawGames], per_game: f64) -> (Vec<TrendPoint>, Option<(f64, f64)>, Option<PatchDelta>) {
    let all_games = |day: u32, patch: &str| games.iter().find(|g| g.day == day && g.patch == patch).map_or(0, |g| g.count);
    let point = |d: &RawDate| {
        let (n, total) = (sum_places(&d.places), all_games(d.day, &d.patch));
        (n > 0 && total > 0).then(|| TrendPoint { day: d.day, patch: d.patch.clone(), games: n, avg_place: avg_of(&d.places), pick_rate: per_game * n as f64 / total as f64 })
    };
    let mut trend: Vec<TrendPoint> = dates.iter().filter_map(point).collect();
    trend.sort_by(|a, b| b.day.cmp(&a.day).then_with(|| a.patch.cmp(&b.patch)));
    // Patches by their oldest day (newest patch first); `day` counts back from today.
    let mut patches: Vec<(&str, u32)> = Vec::new();
    for t in &trend {
        match patches.iter_mut().find(|(p, _)| *p == t.patch) {
            Some(e) => e.1 = e.1.max(t.day),
            None => patches.push((&t.patch, t.day)),
        }
    }
    patches.sort_by_key(|(_, oldest)| *oldest);
    let latest_of = |patch: &str| trend.iter().filter(|t| t.patch == patch).min_by_key(|t| t.day);
    let Some(now) = patches.first().and_then(|(p, _)| latest_of(p)) else { return (trend, None, None) };
    let headline = Some((now.avg_place, now.pick_rate));
    let delta = patches.get(1).and_then(|(prev, _)| {
        let mut before = latest_of(prev)?;
        // A thin day (patch day one) is compared with the next one when that has more games.
        let total = |t: &TrendPoint| all_games(t.day, &t.patch);
        if total(before) < MIN_COMPARE_GAMES {
            if let Some(next) = trend.iter().find(|t| t.patch == *prev && t.day == before.day + 1) {
                if total(next) > total(before) {
                    before = next;
                }
            }
        }
        Some(PatchDelta { vs_patch: before.patch.clone(), avg_place: now.avg_place - before.avg_place, pick_rate: now.pick_rate - before.pick_rate })
    });
    (trend, headline, delta)
}

/// Builds the whole view model. `known_item` drops items the game data does not know (their
/// icons / names would be blank); `query` decides which games are the baseline of the scores.
pub fn compute_unit_detail(raw: &UnitDetailRaw, query: &UnitDetailQuery, known_item: &dyn Fn(&str) -> bool) -> UnitDetailData {
    let o = &raw.overall;
    let (mut games, mut sum) = (0u64, 0f64);
    let (mut base_games, mut base_sum) = (0u64, 0f64);
    for l in &o.levels {
        let n = sum_places(&l.places);
        let s: f64 = l.places.iter().enumerate().map(|(i, c)| (i + 1) as f64 * *c as f64).sum();
        games += n;
        sum += s;
        let (Some(&star), Some(&items)) = (l.lvl_items.first(), l.lvl_items.get(1)) else { continue };
        if star <= 4 && (query.stars.is_empty() || query.stars.contains(&star)) && (query.num_items == 0 || query.num_items == items) {
            base_games += n;
            base_sum += s;
        }
    }
    let avg_place = if games > 0 { sum / games as f64 } else { 0. };
    // Nothing matches the filter: fall back to every game, like the page does.
    let (m, d) = if base_games > 0 { (base_games as f64, base_sum / base_games as f64) } else { (games as f64, avg_place) };

    let biggest_item = raw.items.items.iter().map(|r| sum_places(&r.places)).max().unwrap_or(0).max(1) as f64;
    let mut items: Vec<ScoredRow> = Vec::new();
    for r in &raw.items.items {
        let n = sum_places(&r.places);
        let Some(id) = first_copy(&r.item_name).filter(|id| n > 0 && known_item(id)) else { continue };
        let share = n as f64 / m;
        // A very common item has barely any "other" games to compare with: cap its weight.
        let weight = if share > 0.85 { m * (0.85 + 0.1 * share / 3.) } else { n as f64 };
        let (avg, change) = place_change(&r.places, d, m, weight);
        let damp = if share < 0.08 { (share / 0.08).sqrt() } else { 1. };
        let score = -(change - 0.5) * 0.7 * damp * (n as f64 / biggest_item).powf(0.1);
        items.push(ScoredRow { items: vec![id.to_string()], games: n, share, avg_place: avg, place_change: change, win: r.places[0] as f64 / n as f64, top4: r.places[..4].iter().sum::<u64>() as f64 / n as f64, tier: 'D', score });
    }
    let mut builds: Vec<ScoredRow> = Vec::new();
    for r in &raw.items.builds {
        let ids: Vec<&str> = r.build_names.split('|').filter(|s| !s.is_empty()).collect();
        let n = sum_places(&r.places);
        if n == 0 || ids.is_empty() || !ids.iter().all(|id| known_item(id)) {
            continue;
        }
        let share = n as f64 / m;
        let (avg, change) = place_change(&r.places, d, m, n as f64);
        let mut weight = if share < 0.01 { (share / 0.01).sqrt() } else { 1. } * (ids.len() as f64 / 3.).powi(2);
        if r.build_names.contains("ThiefsGloves") {
            weight /= 30.;
        }
        let score = -(change - 0.5) * 0.7 * weight * (n as f64 / biggest_item).powf(0.1);
        builds.push(ScoredRow { items: ids.iter().map(|s| s.to_string()).collect(), games: n, share, avg_place: avg, place_change: change, win: r.places[0] as f64 / n as f64, top4: r.places[..4].iter().sum::<u64>() as f64 / n as f64, tier: 'D', score });
    }
    assign_tiers(&mut items);
    assign_tiers(&mut builds);
    items.sort_by(|a, b| b.score.total_cmp(&a.score));
    builds.sort_by(|a, b| b.score.total_cmp(&a.score));

    let (cells, position) = positions(o);
    let (trend, pick_rate, delta) = trend_and_delta(o);
    UnitDetailData { games, avg_place, pick_rate, delta, stars: distribution(o, true), num_items: distribution(o, false), cells, position, builds, items, trend }
}
