//! Ranks comps for the item components a player holds ("Đồ khởi đầu"). Pure and season-agnostic:
//! everything comes from the snapshot's recipes and comps' carry builds.
//!
//! Score = `FIT_WEIGHT * fit_part + STRENGTH_WEIGHT * strength` (minus a small penalty for
//! situational comps), where
//! - `fit` = held components the comp can use / held components (multiset intersection with
//!   `component_priority`, so duplicates only count as often as the comp needs them);
//! - `fit_part` = `fit + PAIR_BONUS * pairs` capped at 1, a pair being two held components that
//!   craft an item one of the comp's carries actually builds (counted per distinct item, at most
//!   `held / 2` since a component goes into one craft only);
//! - `strength` = the comp's average placement normalized over the non-situational comps (best 1,
//!   worst 0, clamped).
//!
//! Comps that use none of the held components are left out of the result.

use crate::meta_snapshot::MetaSnapshot;
use std::collections::{HashMap, HashSet};

pub const FIT_WEIGHT: f64 = 0.55;
pub const STRENGTH_WEIGHT: f64 = 0.45;
/// Added to `fit` per distinct (item, carry) pair the held components can craft.
pub const PAIR_BONUS: f64 = 0.15;
/// Subtracted from the final score of situational (rarely picked) comps.
pub const SITUATIONAL_PENALTY: f64 = 0.08;

/// An item craftable from two held components that a carry of the comp builds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CraftPair {
    pub item: String,
    /// Carry unit id that wants the item.
    pub unit: String,
}

#[derive(Debug, Clone)]
pub struct CompMatch {
    /// Index into `MetaSnapshot::comps`.
    pub comp_index: usize,
    pub score: f64,
    /// Used held components / held components, 0..1.
    pub fit: f64,
    pub strength: f64,
    /// Held components the comp can use, with how many copies.
    pub used: Vec<(String, u32)>,
    pub used_total: u32,
    pub held_total: u32,
    pub pairs: Vec<CraftPair>,
}

/// Held component copies as `(id, count)` plus the total.
fn count_held(held: &[String]) -> HashMap<&str, u32> {
    let mut counts: HashMap<&str, u32> = HashMap::new();
    for id in held {
        *counts.entry(id.as_str()).or_default() += 1;
    }
    counts
}

/// Unordered pairs of held components (a pair of the same id needs two copies), as sorted ids.
fn held_pairs<'a>(counts: &HashMap<&'a str, u32>) -> Vec<(&'a str, &'a str)> {
    let mut ids: Vec<&str> = counts.keys().copied().collect();
    ids.sort_unstable();
    let mut out = Vec::new();
    for (i, a) in ids.iter().enumerate() {
        if counts[a] >= 2 {
            out.push((*a, *a));
        }
        out.extend(ids[i + 1..].iter().map(|b| (*a, *b)));
    }
    out
}

/// Every item craftable from two of the held components, deduped, sorted by display name.
pub fn craftable_from(snapshot: &MetaSnapshot, held: &[String]) -> Vec<String> {
    let counts = count_held(held);
    let mut seen = HashSet::new();
    let mut items: Vec<String> = held_pairs(&counts)
        .into_iter()
        .filter_map(|(a, b)| snapshot.item_from_components(a, b))
        .filter(|item| seen.insert(*item))
        .map(str::to_string)
        .collect();
    items.sort_by_key(|id| snapshot.item_name(id));
    items
}

/// Comps ranked best first for the held components; empty when nothing is held.
pub fn find_comps(snapshot: &MetaSnapshot, held: &[String]) -> Vec<CompMatch> {
    if held.is_empty() {
        return Vec::new();
    }
    let counts = count_held(held);
    let held_total = held.len() as u32;
    let crafts: Vec<(&str, &str, &str)> =
        held_pairs(&counts).into_iter().filter_map(|(a, b)| snapshot.item_from_components(a, b).map(|item| (a, b, item))).collect();

    // Normalize over mainstream comps only: situational outliers would squash everyone's strength.
    let range = |only_mainstream: bool| {
        let places = snapshot.comps.iter().filter(|c| !only_mainstream || !c.situational).map(|c| c.stats.avg_place).filter(|p| p.is_finite());
        places.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| (lo.min(p), hi.max(p)))
    };
    let (mut best, mut worst) = range(true);
    if best > worst {
        (best, worst) = range(false); // only situational comps in the snapshot
    }

    let mut out: Vec<CompMatch> = snapshot
        .comps
        .iter()
        .enumerate()
        .map(|(comp_index, comp)| {
            let need = snapshot.component_priority(comp);
            let mut used: Vec<(String, u32)> = need
                .iter()
                .filter_map(|(id, n)| counts.get(id.as_str()).map(|have| (id.clone(), (*n).min(*have))))
                .collect();
            used.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| snapshot.item_name(&a.0).cmp(&snapshot.item_name(&b.0))));
            let used_total: u32 = used.iter().map(|u| u.1).sum();

            let mut pairs: Vec<CraftPair> = Vec::new();
            for (_, _, item) in &crafts {
                for carry in comp.carries.iter().filter(|c| c.items.iter().any(|i| i == item)) {
                    let pair = CraftPair { item: item.to_string(), unit: carry.unit.clone() };
                    if !pairs.contains(&pair) {
                        pairs.push(pair);
                    }
                }
            }

            // One bonus per distinct crafted item, and a component feeds only one craft.
            let distinct_items = pairs.iter().map(|p| p.item.as_str()).collect::<HashSet<_>>().len() as u32;
            let bonus_pairs = distinct_items.min(held_total / 2);

            let fit = used_total as f64 / held_total as f64;
            let fit_part = (fit + PAIR_BONUS * bonus_pairs as f64).min(1.);
            let strength = if worst > best { ((worst - comp.stats.avg_place) / (worst - best)).clamp(0., 1.) } else { 0.5 };
            let mut score = FIT_WEIGHT * fit_part + STRENGTH_WEIGHT * strength;
            if comp.situational {
                score -= SITUATIONAL_PENALTY;
            }
            CompMatch { comp_index, score, fit, strength, used, used_total, held_total, pairs }
        })
        .filter(|m| m.used_total > 0) // a comp that uses none of the held components is no answer
        .collect();
    out.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| snapshot.comps[a.comp_index].stats.avg_place.total_cmp(&snapshot.comps[b.comp_index].stats.avg_place))
    });
    out
}
