//! "Mở khóa Smeech": a champion unlocked by having N non-unique traits active at level L.
//! The goal is read from the snapshot (`UnitInfo.unlock`), never hardcoded per set. The search
//! finds the smallest boards (≤ L champions) reaching N traits, always containing the champions
//! the player pinned (e.g. Lucian + Bard) and counting the emblems they hold.

use crate::meta_snapshot::{MetaSnapshot, TraitInfo};
use std::collections::{HashMap, HashSet};

/// Partial boards kept per search depth (beam search).
const BEAM_WIDTH: usize = 1500;
/// Pool size limit of the `u128` board masks.
const MAX_POOL: usize = 128;

/// The trait-count unlock of the current set.
#[derive(Debug, Clone, PartialEq)]
pub struct TraitUnlockGoal {
    /// Asset id of the locked champion (`DA_Smeech19`).
    pub unit: String,
    /// Player level required (= board slots).
    pub level: u8,
    /// Non-unique traits that must be active at once.
    pub traits_needed: u32,
    /// The condition text as the game words it.
    pub condition: String,
}

/// Finds the champion unlocked by activating a number of traits (its condition mentions
/// "tộc/hệ" / "trait" and a number, and it has a level requirement).
pub fn trait_unlock_goal(s: &MetaSnapshot) -> Option<TraitUnlockGoal> {
    let mut ids: Vec<&String> = s.units.keys().collect();
    ids.sort();
    ids.into_iter().find_map(|id| {
        let unlock = s.units[id].unlock.as_ref()?;
        let level = unlock.level_required?;
        unlock.conditions.iter().find_map(|text| {
            let lower = text.to_lowercase();
            if !(lower.contains("tộc/hệ") || lower.contains("trait")) {
                return None;
            }
            let digits: String = text.chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit()).collect();
            let traits_needed = digits.parse().ok().filter(|n| *n > 0)?;
            Some(TraitUnlockGoal { unit: id.clone(), level, traits_needed, condition: text.clone() })
        })
    })
}

/// A trait counts toward the unlock unless it is unique (only a breakpoint of 1) or has no
/// breakpoints in the data.
pub fn counts_toward_unlock(t: &TraitInfo) -> bool {
    !t.breakpoints.is_empty() && !t.breakpoints.iter().all(|b| *b == 1)
}

/// What the player wants the boards built around.
#[derive(Debug, Clone, Default)]
pub struct UnlockSearch {
    /// Champions every board must contain (asset ids).
    pub pinned: Vec<String>,
    /// Trait ids of emblems held; each adds 1 to its trait (worn by a champion lacking it).
    pub emblems: Vec<String>,
    /// Champion costs left out of the suggestions (pinned champions always stay).
    pub exclude_costs: Vec<u8>,
    /// Leave out champions that need their own unlock first.
    pub exclude_locked: bool,
    pub max_results: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UnlockBoard {
    /// Pinned champions first, then the added ones by cost.
    pub units: Vec<String>,
    /// Champions to add on top of the pinned ones.
    pub added: usize,
    /// Active counting traits `(trait id, count)`, highest count first.
    pub active: Vec<(String, u32)>,
    /// Started but inactive counting traits `(trait id, count, first breakpoint)`.
    pub near: Vec<(String, u32, u32)>,
    pub total_cost: u32,
}

/// Search pool: one entry per champion, its counting traits as indices into `traits`.
struct Pool {
    /// The first `pinned` entries are the pinned champions.
    pinned: usize,
    units: Vec<(String, u32, Vec<usize>)>,
    /// `(trait id, first breakpoint, emblems held)`.
    traits: Vec<(String, u32, u32)>,
}

fn build_pool(s: &MetaSnapshot, goal: &TraitUnlockGoal, q: &UnlockSearch) -> Pool {
    let mut trait_ids: Vec<&String> = s.traits.iter().filter(|(_, t)| counts_toward_unlock(t)).map(|(id, _)| id).collect();
    trait_ids.sort();
    let index: HashMap<&str, usize> = trait_ids.iter().enumerate().map(|(i, id)| (id.as_str(), i)).collect();
    let traits = trait_ids
        .iter()
        .map(|id| {
            let emblems = q.emblems.iter().filter(|e| e == id).count() as u32;
            ((*id).clone(), s.traits[*id].breakpoints[0], emblems)
        })
        .collect();
    let goal_name = s.units.get(&goal.unit).map(|u| u.name.as_str()).unwrap_or_default();
    let entry = |id: &str| {
        let u = &s.units[id];
        let traits: Vec<usize> = u.traits.iter().filter_map(|t| index.get(t.as_str()).copied()).collect();
        (id.to_string(), u32::from(u.cost), traits)
    };
    let mut pinned_names: HashSet<&str> = HashSet::new();
    let mut units: Vec<(String, u32, Vec<usize>)> = Vec::new();
    for id in q.pinned.iter().take(MAX_POOL) {
        if s.units.get(id).is_some_and(|u| pinned_names.insert(u.name.as_str())) {
            units.push(entry(id));
        }
    }
    let pinned = units.len();
    for (id, u) in s.champion_pool() {
        let keep = u.name != goal_name
            && !pinned_names.contains(u.name.as_str())
            && !q.exclude_costs.contains(&u.cost)
            && !(q.exclude_locked && u.unlock.is_some());
        if keep && units.len() < MAX_POOL {
            let e = entry(id);
            if !e.2.is_empty() {
                units.push(e);
            }
        }
    }
    Pool { pinned, units, traits }
}

/// Trait counts of a board mask, emblems included (only on champions lacking the trait).
fn trait_counts(pool: &Pool, mask: u128) -> Vec<u32> {
    let mut counts = vec![0u32; pool.traits.len()];
    let mut size = 0u32;
    for (i, (_, _, traits)) in pool.units.iter().enumerate() {
        if mask & (1u128 << i) != 0 {
            size += 1;
            for t in traits {
                counts[*t] += 1;
            }
        }
    }
    for (t, (_, _, emblems)) in pool.traits.iter().enumerate() {
        counts[t] += (*emblems).min(size.saturating_sub(counts[t]));
    }
    counts
}

fn active_count(pool: &Pool, counts: &[u32]) -> u32 {
    counts.iter().zip(&pool.traits).filter(|(c, (_, bp, _))| **c >= *bp).count() as u32
}

/// Beam score: active traits, plus partial progress toward the next ones.
fn score(pool: &Pool, counts: &[u32]) -> f32 {
    counts
        .iter()
        .zip(&pool.traits)
        .map(|(c, (_, bp, _))| if *c >= *bp { 10. } else { 8. * *c as f32 / *bp as f32 })
        .sum()
}

/// Boards of at most `goal.level` champions with `goal.traits_needed` active counting traits,
/// fewest champions to add first, then more active traits, then cheaper.
pub fn find_unlock_boards(s: &MetaSnapshot, goal: &TraitUnlockGoal, q: &UnlockSearch) -> Vec<UnlockBoard> {
    let pool = build_pool(s, goal, q);
    let pinned = pool.pinned;
    let slots = usize::from(goal.level);
    if pinned > slots {
        return Vec::new();
    }
    let start: u128 = (0..pinned).fold(0, |m, i| m | (1u128 << i));
    let mut found: HashSet<u128> = HashSet::new();
    let mut min_size: Option<usize> = None;
    let mut frontier = vec![start];
    if active_count(&pool, &trait_counts(&pool, start)) >= goal.traits_needed {
        found.insert(start);
        min_size = Some(pinned);
    }
    for size in pinned + 1..=slots {
        // Stop one size past the smallest complete boards (bigger ones only add filler).
        let enough = found.len() >= q.max_results.max(1);
        if min_size.is_some_and(|m| size > m + 1 || enough) || frontier.is_empty() {
            break;
        }
        let mut next: HashSet<u128> = HashSet::new();
        for m in &frontier {
            for i in pinned..pool.units.len() {
                let bit = 1u128 << i;
                if m & bit == 0 {
                    next.insert(m | bit);
                }
            }
        }
        let mut partial: Vec<(f32, u128)> = Vec::new();
        for m in next {
            // A complete board plus one filler champion (only one size past the smallest).
            if (0..pool.units.len()).any(|i| m & (1u128 << i) != 0 && found.contains(&(m & !(1u128 << i)))) {
                continue;
            }
            let counts = trait_counts(&pool, m);
            if active_count(&pool, &counts) >= goal.traits_needed {
                found.insert(m);
                min_size.get_or_insert(size);
            } else {
                partial.push((score(&pool, &counts), m));
            }
        }
        partial.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        partial.truncate(BEAM_WIDTH);
        frontier = partial.into_iter().map(|(_, m)| m).collect();
    }
    let mut boards: Vec<UnlockBoard> = found.into_iter().map(|m| to_board(s, &pool, m, pinned)).collect();
    boards.sort_by(|a, b| {
        a.added.cmp(&b.added).then(b.active.len().cmp(&a.active.len())).then(a.total_cost.cmp(&b.total_cost)).then(a.units.cmp(&b.units))
    });
    boards.truncate(q.max_results.max(1));
    boards
}

fn to_board(s: &MetaSnapshot, pool: &Pool, mask: u128, pinned: usize) -> UnlockBoard {
    let mut chosen: Vec<usize> = (0..pool.units.len()).filter(|i| mask & (1u128 << i) != 0).collect();
    chosen.sort_by_key(|i| (*i >= pinned, pool.units[*i].1, s.units[&pool.units[*i].0].name.clone()));
    let counts = trait_counts(pool, mask);
    let mut active: Vec<(String, u32)> = Vec::new();
    let mut near: Vec<(String, u32, u32)> = Vec::new();
    for (c, (id, bp, _)) in counts.iter().zip(&pool.traits) {
        if *c >= *bp {
            active.push((id.clone(), *c));
        } else if *c > 0 {
            near.push((id.clone(), *c, *bp));
        }
    }
    active.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    near.sort_by(|a, b| (a.2 - a.1).cmp(&(b.2 - b.1)).then(a.0.cmp(&b.0)));
    UnlockBoard {
        added: chosen.len() - pinned.min(chosen.len()),
        total_cost: chosen.iter().map(|i| pool.units[*i].1).sum(),
        units: chosen.into_iter().map(|i| pool.units[i].0.clone()).collect(),
        active,
        near,
    }
}
