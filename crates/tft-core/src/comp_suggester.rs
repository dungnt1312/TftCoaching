//! Ranks meta comps for the local player's current board: how much of the comp they already
//! have (units weighted by cost, carries count double, upgraded units more), how well their items
//! fit the comp's carry builds, and how strong the comp is in the meta. Pure, no I/O.

use crate::gep_player_state::PlayerState;
use crate::item_allocation::{CarryItemPlan, plan_carry_items};
use crate::meta_snapshot::{MetaComp, MetaSnapshot};
use serde::Serialize;

/// (units, items, strength) weights. Early (stage ≤ 2) units are fluid and items decide the
/// direction; later the board you already built matters most. Meta strength keeps a 30% say so
/// weak niche comps (top 4 < 40%) do not outrank strong ones on a partial match.
const EARLY_WEIGHTS: (f32, f32, f32) = (0.30, 0.40, 0.30);
const LATE_WEIGHTS: (f32, f32, f32) = (0.50, 0.20, 0.30);
const CARRY_MULTIPLIER: f32 = 2.;
const UPGRADED_BONUS: f32 = 1.5;

#[derive(Debug, Clone, Serialize)]
pub struct Suggestion {
    /// Index into `MetaSnapshot::comps`.
    pub comp_index: usize,
    /// 0..1
    pub score: f32,
    pub unit_score: f32,
    pub item_score: f32,
    pub strength: f32,
    pub matched_units: Vec<String>,
    pub missing_units: Vec<String>,
    pub carry_items: Vec<CarryItemPlan>,
}

/// 0..1, 1 = best average placement among the comps.
fn strength_of(comp: &MetaComp, best: f64, worst: f64) -> f32 {
    if worst - best < f64::EPSILON { 1. } else { ((worst - comp.stats.avg_place) / (worst - best)) as f32 }
}

pub fn suggest(snapshot: &MetaSnapshot, state: &PlayerState, limit: usize) -> Vec<Suggestion> {
    let (best, worst) = snapshot
        .comps
        .iter()
        .fold((f64::MAX, f64::MIN), |(lo, hi), c| (lo.min(c.stats.avg_place), hi.max(c.stats.avg_place)));
    let (wu, wi, ws) = if state.stage_major().unwrap_or(1) <= 2 { EARLY_WEIGHTS } else { LATE_WEIGHTS };
    // Every item the player holds: on units and on the item bench.
    let held: Vec<String> = state.units.iter().flat_map(|u| u.items.iter().cloned()).chain(state.bench_items.iter().cloned()).collect();

    let mut ranked: Vec<Suggestion> = snapshot
        .comps
        .iter()
        .enumerate()
        .map(|(comp_index, comp)| {
            let (unit_score, matched_units, missing_units) = score_units(snapshot, comp, state);
            let (carry_items, item_score) = plan_carry_items(snapshot, &comp.carries, &held);
            let strength = strength_of(comp, best, worst);
            let score = if state.is_empty() { strength } else { wu * unit_score + wi * item_score + ws * strength };
            Suggestion { comp_index, score, unit_score, item_score, strength, matched_units, missing_units, carry_items }
        })
        .collect();
    ranked.sort_by(|a, b| b.score.total_cmp(&a.score));
    ranked.truncate(limit);
    ranked
}

/// (0..1 score, units of the comp the player has, units still missing).
fn score_units(snapshot: &MetaSnapshot, comp: &MetaComp, state: &PlayerState) -> (f32, Vec<String>, Vec<String>) {
    let (mut have, mut total) = (0f32, 0f32);
    let (mut matched, mut missing) = (Vec::new(), Vec::new());
    for unit in &comp.units {
        let carry = comp.carries.iter().any(|c| &c.unit == unit);
        let weight = f32::from(snapshot.unit_cost(unit).max(1)) * if carry { CARRY_MULTIPLIER } else { 1. };
        total += weight;
        match state.units.iter().filter(|u| &u.name == unit).map(|u| u.star).max() {
            Some(star) => {
                have += weight * if star >= 2 { UPGRADED_BONUS } else { 1. };
                matched.push(unit.clone());
            }
            None => missing.push(unit.clone()),
        }
    }
    let score = if total > 0. { (have / total).min(1.) } else { 0. };
    (score, matched, missing)
}
