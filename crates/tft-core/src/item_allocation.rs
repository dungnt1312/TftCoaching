//! Matches the items a player holds against a comp's carry builds: each wanted item is either
//! already owned, craftable from two held components, or missing. Every held item / component is
//! used at most once (greedy, carries in the comp's order).

use crate::meta_snapshot::{CarryBuild, MetaSnapshot};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ItemOwnership {
    Owned,
    Craftable,
    Missing,
}

#[derive(Debug, Clone, Serialize)]
pub struct CarryItemPlan {
    pub unit: String,
    pub items: Vec<(String, ItemOwnership)>,
}

/// Credit for a craftable item relative to an owned one.
const CRAFTABLE_CREDIT: f32 = 0.8;

fn take(pool: &mut Vec<String>, id: &str) -> bool {
    match pool.iter().position(|p| p == id) {
        Some(at) => {
            pool.swap_remove(at);
            true
        }
        None => false,
    }
}

/// Plans `carries` against `held` items; returns the per-carry plan and a 0..1 item score.
pub fn plan_carry_items(snapshot: &MetaSnapshot, carries: &[CarryBuild], held: &[String]) -> (Vec<CarryItemPlan>, f32) {
    let mut pool: Vec<String> = held.to_vec();
    let mut plans = Vec::with_capacity(carries.len());
    // First pass: completed items already held (so a component isn't spent on something we own).
    let mut owned_flags: Vec<Vec<bool>> = carries.iter().map(|c| c.items.iter().map(|i| take(&mut pool, i)).collect()).collect();
    let (mut credit, mut total) = (0f32, 0f32);
    for (carry, owned) in carries.iter().zip(owned_flags.iter_mut()) {
        let mut items = Vec::with_capacity(carry.items.len());
        for (item, is_owned) in carry.items.iter().zip(owned.iter()) {
            total += 1.;
            let status = if *is_owned {
                credit += 1.;
                ItemOwnership::Owned
            } else if craft_from_pool(snapshot, item, &mut pool) {
                credit += CRAFTABLE_CREDIT;
                ItemOwnership::Craftable
            } else {
                ItemOwnership::Missing
            };
            items.push((item.clone(), status));
        }
        plans.push(CarryItemPlan { unit: carry.unit.clone(), items });
    }
    let score = if total > 0. { credit / total } else { 0. };
    (plans, score)
}

/// Takes both components of `item` from the pool when both are there.
fn craft_from_pool(snapshot: &MetaSnapshot, item: &str, pool: &mut Vec<String>) -> bool {
    let Some(recipe) = snapshot.items.get(item).map(|i| &i.recipe).filter(|r| r.len() == 2) else { return false };
    let mut trial = pool.clone();
    if take(&mut trial, &recipe[0]) && take(&mut trial, &recipe[1]) {
        *pool = trial;
        return true;
    }
    false
}
