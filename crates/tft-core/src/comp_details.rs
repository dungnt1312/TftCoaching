//! Per-comp detail from MetaTFT (`tft-comps-api/comp_details`), loaded lazily when a comp is
//! selected: level timings, unit/star stats, alternative item builds, board variants, early boards,
//! trait levels, rank spread, counters and the most common hex of every unit.
//!
//! Nothing here is tied to a set: ids are taken from the data, the cluster id is derived from the
//! comp id string, the board size from the cells seen, and a missing section simply stays empty
//! (the UI hides empty sections). Recommended augments come from the pro guides' tier lists (MetaTFT
//! web data, tier only); the live game's augments are never read.
//! `parse_comp_details` is pure; `fetch_comp_details` goes through `http_json_cache` (3 h TTL).

use crate::comp_augments::{merge_guide_augments, CompAugment};
use crate::comp_pro_guides::{normalize_pro_guides, ProGuide, RawProComp};
use crate::http_json_cache::get_cached_json;
use crate::meta_snapshot_builder::split_trait_tier;
use crate::metatft_raw_models::{RawCountAvg, null_as_default};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Deserializer};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

const COMPS_API: &str = "https://api-hc.metatft.com/tft-comps-api";
/// A comp's detail is reused for 3 hours without asking MetaTFT again.
const TTL_COMP_DETAILS_MS: u64 = 3 * 60 * 60 * 1000;
/// Hexes per board row (every TFT set since set 1); the row count is derived from the data.
pub const BOARD_COLS: u8 = 7;
/// Alternative builds kept per unit.
const BUILDS_PER_UNIT: usize = 4;
/// Board variants / early boards kept per level.
const BOARDS_PER_LEVEL: usize = 8;

// ---------------------------------------------------------------- normalized model

#[derive(Debug, Clone, Default)]
pub struct CompDetails {
    pub comp_id: String,
    pub games: f64,
    pub avg_place: f64,
    /// Oldest day first; `day` is "MM-DD".
    pub trends: Vec<TrendDay>,
    /// Final board level distribution, by level.
    pub final_levels: Vec<FinalLevel>,
    /// When players typically reach each level, by level.
    pub level_timings: Vec<LevelTiming>,
    /// Average rerolls spent while at each level (MetaTFT: `rerolls / matches`), by level.
    pub avg_rerolls: BTreeMap<u8, f64>,
    /// Most played first.
    pub units: Vec<UnitDetail>,
    /// Alternative builds per unit id, best score first (the most common build is usually first).
    pub builds: HashMap<String, Vec<UnitBuild>>,
    /// Every item seen in any build of the comp (`builds` keeps only the best few per unit), sorted.
    pub build_items: Vec<String>,
    /// Board variants by final level, best score first.
    pub options: BTreeMap<u8, Vec<BoardOption>>,
    /// Early boards by level, most played first.
    pub early: BTreeMap<u8, Vec<EarlyBoard>>,
    /// Most played first.
    pub traits: Vec<TraitDetail>,
    /// Lowest rank first.
    pub ranks: Vec<RankRow>,
    /// Match-ups by `place_change` descending (worst first); the comp itself is excluded.
    pub counters: Vec<Counter>,
    /// Per unit id: (cell 1-based, boards) best first.
    pub positions: HashMap<String, Vec<(u8, f64)>>,
    /// Pro-player guides (notes, boards, variations), best first; empty when none.
    pub pro_guides: Vec<ProGuide>,
    /// Recommended augments merged from the pro guides (featured first, then tier S..D); empty when none.
    pub augments: Vec<CompAugment>,
}

#[derive(Debug, Clone, Default)]
pub struct TrendDay {
    pub day: String,
    pub games: f64,
    pub avg_place: f64,
}

#[derive(Debug, Clone, Default)]
pub struct FinalLevel {
    pub level: u8,
    pub games: f64,
    pub avg_place: f64,
}

#[derive(Debug, Clone, Default)]
pub struct LevelTiming {
    pub level: u8,
    /// "3-2".
    pub stage_round: String,
    pub games: f64,
}

#[derive(Debug, Clone, Default)]
pub struct UnitDetail {
    pub unit: String,
    /// 0..1+ copies of the unit per board of this comp.
    pub play_rate: f64,
    pub avg_place: f64,
    pub games: f64,
    /// By star level.
    pub stars: Vec<StarShare>,
}

#[derive(Debug, Clone, Default)]
pub struct StarShare {
    pub star: u8,
    /// Share of this unit's appearances, 0..1.
    pub share: f64,
    pub avg_place: f64,
    pub games: f64,
}

#[derive(Debug, Clone, Default)]
pub struct UnitBuild {
    pub items: Vec<String>,
    pub games: f64,
    pub avg_place: f64,
    /// Placement change vs the unit's other builds (negative = better).
    pub place_change: f64,
}

#[derive(Debug, Clone, Default)]
pub struct BoardOption {
    pub units: Vec<String>,
    /// (trait id, tier).
    pub traits: Vec<(String, u8)>,
    pub avg_place: f64,
    pub games: f64,
}

#[derive(Debug, Clone, Default)]
pub struct EarlyBoard {
    pub units: Vec<String>,
    pub games: f64,
    pub avg_place: f64,
    /// Round win rate 0..1.
    pub win_rate: f64,
}

#[derive(Debug, Clone, Default)]
pub struct TraitDetail {
    pub trait_id: String,
    pub games: f64,
    pub levels: Vec<TraitLevel>,
}

#[derive(Debug, Clone, Default)]
pub struct TraitLevel {
    /// Active tier (1-based index into the trait's breakpoints).
    pub tier: u8,
    pub games: f64,
    pub avg_place: f64,
}

#[derive(Debug, Clone, Default)]
pub struct RankRow {
    /// Raw MetaTFT rank id ("GOLD", "RANKUNKNOWN").
    pub rank: String,
    pub games: f64,
    pub avg_place: f64,
    pub pick_rate: f64,
}

#[derive(Debug, Clone, Default)]
pub struct Counter {
    /// Cluster id of the opposing comp (a `MetaComp::id`).
    pub against: String,
    /// Our average placement change when this comp is in the lobby (positive = worse for us).
    pub place_change: f64,
    /// 0..1 board overlap with this comp.
    pub similarity: f64,
}

/// One unit on the board preview.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardPlacement {
    pub unit: String,
    /// 1-based cell as MetaTFT numbers them.
    pub cell: u8,
}

/// `(row counted from the back row, column)` of a 1-based cell. MetaTFT numbers rows from the
/// back row (cells 1-7, where carries stand) to the front row (the last 7 cells, tanks).
pub fn cell_row_col(cell: u8) -> (u8, u8) {
    let i = cell.saturating_sub(1);
    (i / BOARD_COLS, i % BOARD_COLS)
}

impl CompDetails {
    /// Rows of the board, derived from the highest cell seen (at least 1).
    pub fn board_rows(&self) -> u8 {
        let max = self.positions.values().flatten().map(|(c, _)| *c).max().unwrap_or(0);
        cell_row_col(max).0 + 1
    }

    /// Puts each of `units` on its most common free cell. Units whose cells are all taken (or
    /// that have no data) are returned in the second list.
    pub fn board_layout(&self, units: &[String]) -> (Vec<BoardPlacement>, Vec<String>) {
        // Units with the most-used best cell choose first, so the carry keeps its corner.
        let mut order: Vec<&String> = units.iter().collect();
        let strength = |u: &&String| self.positions.get(*u).and_then(|p| p.first()).map_or(0., |(_, n)| *n);
        order.sort_by(|a, b| strength(b).total_cmp(&strength(a)));
        let mut taken: HashSet<u8> = HashSet::new();
        let (mut placed, mut unplaced) = (Vec::new(), Vec::new());
        for unit in order {
            let free = self.positions.get(unit).and_then(|cells| cells.iter().find(|(c, _)| !taken.contains(c)));
            match free {
                Some((cell, _)) => {
                    taken.insert(*cell);
                    placed.push(BoardPlacement { unit: unit.clone(), cell: *cell });
                }
                None => unplaced.push(unit.clone()),
            }
        }
        (placed, unplaced)
    }
}

// ---------------------------------------------------------------- raw JSON shapes

/// A number or numeric string (MetaTFT mixes both, e.g. `"level":"10"` vs `"level":4`) → text.
#[derive(Debug, Default)]
struct Flex(String);

impl<'de> Deserialize<'de> for Flex {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Flex(match serde_json::Value::deserialize(d)? {
            serde_json::Value::String(s) => s,
            serde_json::Value::Number(n) => n.to_string(),
            _ => String::new(),
        }))
    }
}

impl Flex {
    fn num(&self) -> Option<u8> {
        self.0.trim().trim_end_matches(".0").parse().ok()
    }
}

/// Declares a lenient raw struct: every field missing/null → default.
macro_rules! raw {
    ($($name:ident { $($(#[$fm:meta])* $f:ident : $t:ty),* $(,)? })*) => {$(
        #[derive(Debug, Default, Deserialize)]
        struct $name { $( #[serde(default, deserialize_with = "null_as_default")] $(#[$fm])* $f: $t, )* }
    )*};
}

raw! {
    RawDetails { results: RawResults }
    RawResults {
        overall: RawCountAvg,
        trends: Vec<RawDay>,
        final_levels: Vec<RawFinalLevel>,
        levels: Vec<RawTiming>,
        rerolls: HashMap<String, RawRerolls>,
        unit_stats: Vec<RawUnitStat>,
        builds: Vec<RawBuild>,
        options: HashMap<String, Vec<RawOption>>,
        early_options: HashMap<String, Vec<RawEarly>>,
        traits: Vec<RawTrend>,
        ranks: Vec<RawRank>,
        counters: Vec<RawCounter>,
        positioning: RawPositioning,
        #[serde(rename = "proComps")]
        pro_comps: Vec<RawProComp>,
    }
    RawDay { day: String, count: f64, avg: f64 }
    RawFinalLevel { level: Flex, count: f64, avg: f64 }
    RawTiming { level: Flex, stage: Flex, round: Flex, count: f64 }
    RawRerolls { rerolls: f64, matches: f64 }
    RawUnitStat { unit: String, tiers: Vec<RawStar>, count: f64, avg: f64, pcnt: f64 }
    RawStar { tier: Flex, avg: f64, count: f64, pcnt: f64 }
    RawBuild {
        unit: String,
        #[serde(rename = "buildName")]
        build_name: Vec<String>,
        count: f64,
        avg: f64,
        score: f64,
        place_change: f64,
    }
    RawOption { units_list: String, traits_list: String, score: f64, avg: f64, count: f64 }
    RawEarly { unit_list: String, count: f64, avg: f64, win: f64 }
    RawTrend { #[serde(rename = "trait")] trait_id: String, count: f64, levels: Vec<RawTraitLevel> }
    RawTraitLevel { level: Flex, count: f64, avg: f64 }
    RawRank { rank: String, count: f64, avg: f64, pick: f64, rank_sort: f64 }
    RawCounter { against: Flex, place_change: f64, similarity: f64 }
    RawPositioning { units: HashMap<String, RawUnitPositions> }
    RawUnitPositions { positions: Vec<RawCell> }
    RawCell { cell: String, count: f64 }
}

// ---------------------------------------------------------------- parsing

fn split_amp(s: &str) -> Vec<String> {
    s.split('&').map(str::trim).filter(|p| !p.is_empty()).map(String::from).collect()
}

/// "2026-12-03T00:00:00.000Z" → "12-03".
fn short_day(day: &str) -> String {
    day.get(5..10).unwrap_or(day).to_string()
}

fn level_keyed<T, R>(map: HashMap<String, Vec<R>>, limit: usize, convert: impl Fn(R) -> T) -> BTreeMap<u8, Vec<T>> {
    map.into_iter()
        .filter_map(|(level, rows)| Some((level.trim().parse::<u8>().ok()?, rows.into_iter().take(limit).map(&convert).collect::<Vec<_>>())))
        .filter(|(_, rows)| !rows.is_empty())
        .collect()
}

/// Normalizes a `comp_details` response. Errors only when the JSON is not an object at all.
pub fn parse_comp_details(comp_id: &str, json: &str) -> Result<CompDetails> {
    let raw: RawDetails = serde_json::from_str(json).context("comp_details: dữ liệu không đúng định dạng")?;
    Ok(normalize(comp_id, raw.results))
}

fn normalize(comp_id: &str, r: RawResults) -> CompDetails {
    let mut final_levels: Vec<FinalLevel> =
        r.final_levels.iter().filter_map(|l| Some(FinalLevel { level: l.level.num()?, games: l.count, avg_place: l.avg })).collect();
    final_levels.sort_by_key(|l| l.level);

    let mut level_timings: Vec<LevelTiming> = r
        .levels
        .iter()
        // The lowest level has no stage/round (everyone starts there).
        .filter(|t| !t.stage.0.is_empty() && !t.round.0.is_empty())
        .filter_map(|t| Some(LevelTiming { level: t.level.num()?, stage_round: format!("{}-{}", t.stage.0, t.round.0), games: t.count }))
        .collect();
    level_timings.sort_by_key(|t| t.level);

    // Average rerolls per level = rerolls / matches (how MetaTFT's own page computes it); levels
    // with no matches are skipped, and negative sums (bookkeeping noise at low levels) clamp to 0.
    let avg_rerolls: BTreeMap<u8, f64> = r
        .rerolls
        .iter()
        .filter(|(_, v)| v.matches > 0.)
        .filter_map(|(level, v)| Some((Flex(level.clone()).num()?, (v.rerolls / v.matches).max(0.))))
        .collect();

    let mut units: Vec<UnitDetail> = r
        .unit_stats
        .into_iter()
        .filter(|u| !u.unit.is_empty())
        .map(|u| {
            let mut stars: Vec<StarShare> =
                u.tiers.iter().filter_map(|s| Some(StarShare { star: s.tier.num()?, share: s.pcnt, avg_place: s.avg, games: s.count })).collect();
            stars.sort_by_key(|s| s.star);
            UnitDetail { unit: u.unit, play_rate: u.pcnt, avg_place: u.avg, games: u.count, stars }
        })
        .collect();
    units.sort_by(|a, b| b.play_rate.total_cmp(&a.play_rate));

    let mut ranks: Vec<(f64, RankRow)> = r
        .ranks
        .into_iter()
        .map(|x| (x.rank_sort, RankRow { rank: x.rank, games: x.count, avg_place: x.avg, pick_rate: x.pick }))
        .collect();
    ranks.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut traits: Vec<TraitDetail> = r
        .traits
        .into_iter()
        .filter(|t| !t.trait_id.is_empty())
        .map(|t| {
            let mut levels: Vec<TraitLevel> =
                t.levels.iter().filter_map(|l| Some(TraitLevel { tier: l.level.num()?, games: l.count, avg_place: l.avg })).collect();
            levels.sort_by_key(|l| l.tier);
            TraitDetail { trait_id: t.trait_id, games: t.count, levels }
        })
        .collect();
    traits.sort_by(|a, b| b.games.total_cmp(&a.games));

    let own_cluster = comp_id.trim();
    let mut counters: Vec<Counter> = r
        .counters
        .into_iter()
        .filter(|c| !c.against.0.is_empty() && c.against.0 != own_cluster)
        .map(|c| Counter { against: c.against.0, place_change: c.place_change, similarity: c.similarity })
        .collect();
    counters.sort_by(|a, b| b.place_change.total_cmp(&a.place_change));

    let positions = r
        .positioning
        .units
        .into_iter()
        .map(|(unit, p)| {
            let mut cells: Vec<(u8, f64)> =
                p.positions.iter().filter_map(|c| Some((c.cell.strip_prefix("cell_")?.parse::<u8>().ok().filter(|n| *n > 0)?, c.count))).collect();
            cells.sort_by(|a, b| b.1.total_cmp(&a.1));
            (unit, cells)
        })
        .filter(|(_, cells)| !cells.is_empty())
        .collect();

    let build_items: Vec<String> = r.builds.iter().flat_map(|b| b.build_name.iter().cloned()).collect::<BTreeSet<_>>().into_iter().collect();
    let pro_guides = normalize_pro_guides(r.pro_comps);
    let augments = merge_guide_augments(pro_guides.iter().map(|g| g.augments.as_slice()));
    CompDetails {
        comp_id: comp_id.to_string(),
        games: r.overall.count,
        avg_place: r.overall.avg,
        trends: r.trends.into_iter().map(|d| TrendDay { day: short_day(&d.day), games: d.count, avg_place: d.avg }).collect(),
        final_levels,
        level_timings,
        avg_rerolls,
        units,
        builds: group_builds(r.builds),
        build_items,
        options: level_keyed(
            r.options.into_iter().map(|(k, mut rows)| {
                rows.sort_by(|a, b| b.score.total_cmp(&a.score));
                (k, rows)
            }).collect(),
            BOARDS_PER_LEVEL,
            |o| BoardOption {
                units: split_amp(&o.units_list),
                traits: split_amp(&o.traits_list).iter().map(|t| split_trait_tier(t)).collect(),
                avg_place: o.avg,
                games: o.count,
            },
        ),
        early: level_keyed(
            r.early_options.into_iter().map(|(k, mut rows)| {
                rows.sort_by(|a, b| b.count.total_cmp(&a.count));
                (k, rows)
            }).collect(),
            BOARDS_PER_LEVEL,
            |e| EarlyBoard { units: split_amp(&e.unit_list), games: e.count, avg_place: e.avg, win_rate: e.win },
        ),
        traits,
        ranks: ranks.into_iter().map(|(_, r)| r).collect(),
        counters,
        positions,
        pro_guides,
        augments,
    }
}

/// Best builds per unit: highest score first, same item set (any order) only once.
fn group_builds(rows: Vec<RawBuild>) -> HashMap<String, Vec<UnitBuild>> {
    let mut rows: Vec<RawBuild> = rows.into_iter().filter(|b| !b.unit.is_empty() && !b.build_name.is_empty()).collect();
    rows.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut seen: HashSet<(String, Vec<String>)> = HashSet::new();
    let mut out: HashMap<String, Vec<UnitBuild>> = HashMap::new();
    for b in rows {
        let mut key = b.build_name.clone();
        key.sort();
        let list = out.entry(b.unit.clone()).or_default();
        if list.len() < BUILDS_PER_UNIT && seen.insert((b.unit, key)) {
            list.push(UnitBuild { items: b.build_name, games: b.count, avg_place: b.avg, place_change: b.place_change });
        }
    }
    out
}

// ---------------------------------------------------------------- fetching

/// Cluster id the endpoint wants next to the comp id: the comp id without its 3 trailing digits
/// ("430000" → "430"); ids of 3 chars or fewer are used as is.
pub fn cluster_of(comp_id: &str) -> &str {
    comp_id.len().checked_sub(3).filter(|n| *n > 0).map_or(comp_id, |n| &comp_id[..n])
}

pub fn comp_details_url(comp_id: &str) -> String {
    format!("{COMPS_API}/comp_details?comp={comp_id}&cluster_id={}", cluster_of(comp_id))
}

/// Downloads (or reads from the 3 h disk cache) and normalizes one comp's detail. Blocking: call
/// off the UI thread.
pub fn fetch_comp_details(comp_id: &str) -> Result<CompDetails> {
    if comp_id.is_empty() || !comp_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        bail!("mã đội hình không hợp lệ: {comp_id:?}");
    }
    let client = crate::metatft_client::http_client()?;
    let raw: RawDetails = get_cached_json(&client, &comp_details_url(comp_id), TTL_COMP_DETAILS_MS, false)?;
    Ok(normalize(comp_id, raw.results))
}
