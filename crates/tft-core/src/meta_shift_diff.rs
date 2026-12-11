//! "Biến động": what changed in the meta. Pure functions over `MetaSnapshot`s, no IO.
//! - `comp_trends`: in-patch momentum from `MetaComp.trend` (negative = improving).
//! - `diff_snapshots`: current patch vs the previous patch of the same set (comps matched by id,
//!   else by unit-set similarity; units / items / traits matched by id).
//!
//! Every threshold is relative (play rate, Jaccard, standard errors from game counts), so nothing
//! depends on a set's absolute numbers.

use crate::meta_snapshot::{CompStats, CompTier, EntityStat, MetaSnapshot};
use std::collections::{HashMap, HashSet};

// Comp pairing across patches lives in its own private module (file-size limit).
#[path = "meta_shift_comp_matching.rs"]
mod comp_matching;
use comp_matching::match_comps;

/// |trend| below this (average-place units) is noise and never listed.
pub const TREND_DEAD_ZONE: f64 = 0.05;
/// Average-place change below this is not reported between patches.
pub const SHIFT_DEAD_ZONE: f64 = 0.03;
/// Entities played by fewer than this share of boards in either snapshot are ignored.
pub const MIN_PLAY_RATE: f64 = 0.003;
/// Standard deviation of one placement (uniform 1..8 = 2.29), for the standard error of averages.
const PLACEMENT_SD: f64 = 2.29;
/// A move must be at least this many standard errors of the difference to be listed.
const SIGNIFICANCE_Z: f64 = 2.;
/// Length of each top-movers list.
pub const TOP_MOVERS: usize = 8;

/// One comp with its in-patch trend (`trend` < 0 = improving).
#[derive(Debug, Clone, PartialEq)]
pub struct TrendEntry {
    pub comp_id: String,
    pub trend: f64,
}

#[derive(Debug, Clone, Default)]
pub struct CompTrends {
    /// Improving, strongest first.
    pub rising: Vec<TrendEntry>,
    /// Getting worse, strongest first.
    pub falling: Vec<TrendEntry>,
}

/// Rising / falling comps of one snapshot; situational comps and thin trends are skipped.
pub fn comp_trends(snapshot: &MetaSnapshot) -> CompTrends {
    let mut out = CompTrends::default();
    for comp in snapshot.comps.iter().filter(|c| !c.situational) {
        let Some(trend) = comp.trend.filter(|t| t.is_finite() && t.abs() >= TREND_DEAD_ZONE) else { continue };
        let entry = TrendEntry { comp_id: comp.id.clone(), trend };
        if trend < 0. { out.rising.push(entry) } else { out.falling.push(entry) }
    }
    out.rising.sort_by(|a, b| a.trend.total_cmp(&b.trend));
    out.falling.sort_by(|a, b| b.trend.total_cmp(&a.trend));
    out
}

/// A comp present in both patches. Deltas are `current - previous`: a negative `d_avg_place` is
/// an improvement.
#[derive(Debug, Clone)]
pub struct CompMove {
    /// Id in the current snapshot.
    pub comp_id: String,
    pub tier_now: CompTier,
    pub tier_before: CompTier,
    pub avg_place_now: f64,
    pub d_avg_place: f64,
    /// `None` when either side has no top-4 data.
    pub d_top4: Option<f64>,
    pub d_pick_rate: f64,
}

/// A comp of the previous patch with no counterpart now (units/title kept: the old snapshot is
/// not available to the UI's icon lookups).
#[derive(Debug, Clone)]
pub struct GoneComp {
    pub title: String,
    pub units: Vec<String>,
    pub tier: CompTier,
}

/// A champion / item / trait tier present (and played enough) in both patches.
#[derive(Debug, Clone, PartialEq)]
pub struct EntityMove {
    pub id: String,
    /// Trait tier index; 0 for champions and items.
    pub tier: u8,
    pub avg_place_now: f64,
    pub d_avg_place: f64,
    pub d_play_rate: f64,
}

/// Biggest movers: `improved` has negative `d_avg_place` (best first), `worsened` positive.
#[derive(Debug, Clone, Default)]
pub struct Movers {
    pub improved: Vec<EntityMove>,
    pub worsened: Vec<EntityMove>,
}

#[derive(Debug, Clone, Default)]
pub struct MetaShift {
    pub comps_up: Vec<CompMove>,
    pub comps_down: Vec<CompMove>,
    /// Ids of current comps with no previous counterpart.
    pub new_comps: Vec<String>,
    pub gone_comps: Vec<GoneComp>,
    pub units: Movers,
    pub items: Movers,
    pub traits: Movers,
}

/// Is a change in average place real, given both sample sizes? It must clear the fixed dead zone
/// and `SIGNIFICANCE_Z` standard errors (SE from the uniform-placement SD and the game counts).
fn is_significant(delta: f64, games_now: f64, games_before: f64) -> bool {
    if !delta.is_finite() || !(games_now > 0.) || !(games_before > 0.) {
        return false;
    }
    let se = PLACEMENT_SD * (1. / games_now + 1. / games_before).sqrt();
    delta.abs() >= SHIFT_DEAD_ZONE.max(SIGNIFICANCE_Z * se)
}

/// Ranks entity moves: both patches must have played it at least `MIN_PLAY_RATE` and the change
/// must be statistically meaningful; only those are sorted and truncated.
fn movers(current: Vec<(&str, u8, &CompStats, f64)>, previous: Vec<(&str, u8, &CompStats, f64)>) -> Movers {
    let before: HashMap<(&str, u8), (&CompStats, f64)> = previous.into_iter().map(|(id, t, s, r)| ((id, t), (s, r))).collect();
    let mut all = Vec::new();
    for (id, tier, stats, rate) in current {
        let Some((prev_stats, prev_rate)) = before.get(&(id, tier)) else { continue };
        let d_avg_place = stats.avg_place - prev_stats.avg_place;
        if rate < MIN_PLAY_RATE || *prev_rate < MIN_PLAY_RATE || !is_significant(d_avg_place, stats.games, prev_stats.games) {
            continue;
        }
        all.push(EntityMove { id: id.to_string(), tier, avg_place_now: stats.avg_place, d_avg_place, d_play_rate: rate - prev_rate });
    }
    let mut improved: Vec<EntityMove> = all.iter().filter(|m| m.d_avg_place < 0.).cloned().collect();
    let mut worsened: Vec<EntityMove> = all.into_iter().filter(|m| m.d_avg_place > 0.).collect();
    improved.sort_by(|a, b| a.d_avg_place.total_cmp(&b.d_avg_place));
    worsened.sort_by(|a, b| b.d_avg_place.total_cmp(&a.d_avg_place));
    improved.truncate(TOP_MOVERS);
    worsened.truncate(TOP_MOVERS);
    Movers { improved, worsened }
}

fn entity_rows(stats: &[EntityStat]) -> Vec<(&str, u8, &CompStats, f64)> {
    stats.iter().map(|s| (s.id.as_str(), 0, &s.stats, s.play_rate)).collect()
}

/// Current patch vs `previous` (a snapshot of an earlier patch of the same set).
pub fn diff_snapshots(current: &MetaSnapshot, previous: &MetaSnapshot) -> MetaShift {
    let pairs = match_comps(&current.comps, &previous.comps);
    let matched_cur: HashSet<usize> = pairs.iter().map(|p| p.0).collect();
    let matched_prev: HashSet<usize> = pairs.iter().map(|p| p.1).collect();

    // Situational on either side = tiny sample, so the delta is noise; same for non-significant ones.
    let mut moves: Vec<CompMove> = pairs
        .iter()
        .map(|&(ci, pi)| (&current.comps[ci], &previous.comps[pi]))
        .filter(|(c, p)| !c.situational && !p.situational)
        .filter(|(c, p)| is_significant(c.stats.avg_place - p.stats.avg_place, c.stats.games, p.stats.games))
        .map(|(c, p)| CompMove {
            comp_id: c.id.clone(),
            tier_now: c.tier,
            tier_before: p.tier,
            avg_place_now: c.stats.avg_place,
            d_avg_place: c.stats.avg_place - p.stats.avg_place,
            // Comp stats rebuilt from the cluster-overall fallback have top4 = 0: not comparable.
            d_top4: (c.stats.top4 > 0. && p.stats.top4 > 0.).then(|| c.stats.top4 - p.stats.top4),
            d_pick_rate: c.pick_rate - p.pick_rate,
        })
        .collect();
    moves.sort_by(|a, b| a.d_avg_place.total_cmp(&b.d_avg_place));
    let comps_up: Vec<CompMove> = moves.iter().filter(|m| m.d_avg_place < 0.).cloned().collect();
    let mut comps_down: Vec<CompMove> = moves.into_iter().filter(|m| m.d_avg_place > 0.).collect();
    comps_down.reverse();

    let new_comps = current.comps.iter().enumerate().filter(|(i, c)| !matched_cur.contains(i) && !c.situational).map(|(_, c)| c.id.clone()).collect();
    let gone_comps = previous
        .comps
        .iter()
        .enumerate()
        .filter(|(i, c)| !matched_prev.contains(i) && !c.situational)
        .map(|(_, c)| GoneComp { title: c.title.clone(), units: c.units.clone(), tier: c.tier })
        .collect();

    fn trait_rows(s: &MetaSnapshot) -> Vec<(&str, u8, &CompStats, f64)> {
        s.trait_stats.iter().map(|t| (t.id.as_str(), t.tier, &t.stats, t.play_rate)).collect()
    }
    MetaShift {
        comps_up,
        comps_down,
        new_comps,
        gone_comps,
        units: movers(entity_rows(&current.unit_stats), entity_rows(&previous.unit_stats)),
        items: movers(entity_rows(&current.item_stats), entity_rows(&previous.item_stats)),
        traits: movers(trait_rows(current), trait_rows(previous)),
    }
}
