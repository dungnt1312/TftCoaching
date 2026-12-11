//! Team builder: which traits are active for a hand-picked set of champions. Pure, no I/O.

use crate::meta_snapshot::MetaSnapshot;
use std::collections::{BTreeMap, HashSet};

/// One trait present on the picked board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveTrait {
    /// Trait apiName.
    pub id: String,
    /// Distinct champions carrying the trait.
    pub count: u32,
    /// Breakpoints reached; 0 = below the first one (trait inactive).
    pub tier: u8,
    pub breakpoints: Vec<u32>,
    /// Next breakpoint above `count`, `None` once the last one is reached.
    pub next: Option<u32>,
}

/// Traits of `units` (asset ids). A champion counts once per trait however often it is listed.
/// Sorted: active traits first (tier desc, count desc), then inactive ones (count desc); ties by id.
pub fn active_traits(snapshot: &MetaSnapshot, units: &[String]) -> Vec<ActiveTrait> {
    active_traits_with_extra(snapshot, units, &[])
}

/// `active_traits` plus traits granted by items: each `(unit, trait)` pair counts once (an
/// emblem on a champion already having the trait, or a duplicate pair, adds nothing).
pub fn active_traits_with_extra(snapshot: &MetaSnapshot, units: &[String], extra: &[(String, String)]) -> Vec<ActiveTrait> {
    let mut seen_units = HashSet::new();
    let mut counts: BTreeMap<&str, u32> = BTreeMap::new();
    let mut seen_pairs: HashSet<(&str, &str)> = HashSet::new();
    for id in units {
        if !seen_units.insert(id.as_str()) {
            continue;
        }
        let Some(unit) = snapshot.units.get(id) else { continue };
        for t in &unit.traits {
            if seen_pairs.insert((id.as_str(), t.as_str())) {
                *counts.entry(t.as_str()).or_insert(0) += 1;
            }
        }
    }
    for (unit, t) in extra {
        if seen_units.contains(unit.as_str()) && seen_pairs.insert((unit.as_str(), t.as_str())) {
            *counts.entry(t.as_str()).or_insert(0) += 1;
        }
    }
    let mut result: Vec<ActiveTrait> = counts
        .into_iter()
        .map(|(id, count)| {
            let mut breakpoints = snapshot.traits.get(id).map(|t| t.breakpoints.clone()).unwrap_or_default();
            breakpoints.sort_unstable();
            breakpoints.dedup();
            let tier = breakpoints.iter().filter(|b| count >= **b).count().min(u8::MAX as usize) as u8;
            let next = breakpoints.iter().copied().find(|b| *b > count);
            ActiveTrait { id: id.to_string(), count, tier, breakpoints, next }
        })
        .collect();
    // Stable sort keeps the BTreeMap's id order for ties.
    result.sort_by(|a, b| (b.tier > 0).cmp(&(a.tier > 0)).then(b.tier.cmp(&a.tier)).then(b.count.cmp(&a.count)));
    result
}
