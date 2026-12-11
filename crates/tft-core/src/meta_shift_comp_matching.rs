//! Pairs comps of two patches ("same comp, then vs now"). Private submodule of `meta_shift_diff`.
//!
//! MetaTFT comp ids are clustering indices that a re-cluster may reuse for a different comp, so an
//! id match is only trusted when the unit sets still overlap; everything else is matched by
//! unit-set similarity and a shared main carry.

use crate::meta_snapshot::MetaComp;
use std::collections::HashSet;

/// Unit-set Jaccard needed to trust an id match across patches.
pub const MIN_ID_MATCH_SIMILARITY: f64 = 0.5;
/// Unit-set Jaccard needed to call two comps with different ids "the same comp" (2 flex swaps on
/// an 8-unit board = 0.6).
pub const MIN_UNIT_SIMILARITY: f64 = 0.55;

pub fn jaccard(a: &[String], b: &[String]) -> f64 {
    let (a, b): (HashSet<&String>, HashSet<&String>) = (a.iter().collect(), b.iter().collect());
    let union = a.union(&b).count();
    if union == 0 { 0. } else { a.intersection(&b).count() as f64 / union as f64 }
}

/// Main carry = first carry unit; the guard only applies when both comps list carries.
fn same_main_carry(a: &MetaComp, b: &MetaComp) -> bool {
    match (a.carries.first(), b.carries.first()) {
        (Some(x), Some(y)) => x.unit == y.unit,
        _ => true,
    }
}

/// Pairs `(current index, previous index)`. Same id (with similar units) first, then best
/// similarity with a shared main carry; each comp on either side is used at most once.
pub fn match_comps(current: &[MetaComp], previous: &[MetaComp]) -> Vec<(usize, usize)> {
    let mut pairs = Vec::new();
    let (mut used_cur, mut used_prev) = (HashSet::new(), HashSet::new());
    for (ci, c) in current.iter().enumerate() {
        let by_id = previous.iter().position(|p| p.id == c.id);
        if let Some(pi) = by_id.filter(|&pi| jaccard(&c.units, &previous[pi].units) >= MIN_ID_MATCH_SIMILARITY) {
            if used_prev.insert(pi) {
                used_cur.insert(ci);
                pairs.push((ci, pi));
            }
        }
    }
    let mut candidates: Vec<(f64, usize, usize)> = Vec::new();
    for (ci, c) in current.iter().enumerate().filter(|(i, _)| !used_cur.contains(i)) {
        for (pi, p) in previous.iter().enumerate().filter(|(i, _)| !used_prev.contains(i)) {
            let sim = jaccard(&c.units, &p.units);
            if sim >= MIN_UNIT_SIMILARITY && same_main_carry(c, p) {
                candidates.push((sim, ci, pi));
            }
        }
    }
    candidates.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    for (_, ci, pi) in candidates {
        if !used_cur.contains(&ci) && !used_prev.contains(&pi) {
            used_cur.insert(ci);
            used_prev.insert(pi);
            pairs.push((ci, pi));
        }
    }
    pairs
}
