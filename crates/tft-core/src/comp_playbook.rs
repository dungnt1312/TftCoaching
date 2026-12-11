//! "Triển khai đội hình": one comp turned into a game plan in game order — early boards and which
//! components / first items to take, when to level and which boards to transition through, the
//! final board's carries (best build + alternatives), 3★ targets, units to unlock, the comps that
//! hurt it — plus the looked-up player's own record on it. Pure: the UI renders it as is.

use crate::comp_details::{BoardOption, CompDetails, Counter, EarlyBoard, LevelTiming, UnitBuild};
use crate::meta_snapshot::{MetaComp, MetaSnapshot, UnitUnlock};
use crate::player_coaching_analysis::match_meta_comp;
use crate::player_profile::PlayerMatch;

/// Alternative builds shown per carry.
const MAX_ALTERNATIVES: usize = 2;
/// Match-ups shown as threats.
const MAX_THREATS: usize = 3;
/// Placements listed in the personal record.
const MAX_RECENT: usize = 10;

#[derive(Debug, Clone, Default)]
pub struct CarryPlan {
    pub unit: String,
    /// The comp's build for this carry (MetaTFT's most played).
    pub best: Vec<String>,
    /// Other builds that do well, best first (excludes `best`).
    pub alternatives: Vec<UnitBuild>,
}

#[derive(Debug, Clone, Default)]
pub struct PlaybookPlan {
    /// Most played early board per level (ascending level).
    pub early_boards: Vec<(u8, EarlyBoard)>,
    /// Components to collect, most needed first, with copies.
    pub components: Vec<(String, u32)>,
    /// First item to complete for each carry: (carry, item).
    pub first_items: Vec<(String, String)>,
    /// When the comp levels (from MetaTFT's games).
    pub level_plan: Vec<LevelTiming>,
    /// Most common final level.
    pub final_level: Option<u8>,
    /// Best board per level below the final one (transition boards, ascending level).
    pub transitions: Vec<(u8, BoardOption)>,
    pub carries: Vec<CarryPlan>,
    pub three_star: Vec<String>,
    /// Units of the comp that must be unlocked in-game, with how.
    pub locked: Vec<(String, UnitUnlock)>,
    /// Comps that cost this one the most placement when in the lobby (place_change > 0).
    pub threats: Vec<Counter>,
}

/// Builds the plan; `details` = the comp's lazily loaded `comp_details` (None while loading:
/// the parts that come from the comp itself are still filled).
pub fn build_playbook(snapshot: &MetaSnapshot, comp: &MetaComp, details: Option<&CompDetails>) -> PlaybookPlan {
    let locked = comp.units.iter().filter_map(|u| snapshot.units.get(u).and_then(|i| i.unlock.clone()).map(|l| (u.clone(), l))).collect();
    let first_items = comp.carries.iter().filter_map(|c| c.items.first().map(|i| (c.unit.clone(), i.clone()))).collect();
    let mut plan = PlaybookPlan {
        components: snapshot.component_priority(comp),
        first_items,
        three_star: comp.three_star.clone(),
        locked,
        carries: comp.carries.iter().map(|c| CarryPlan { unit: c.unit.clone(), best: c.items.clone(), alternatives: Vec::new() }).collect(),
        ..Default::default()
    };
    let Some(d) = details else { return plan };
    plan.early_boards = d.early.iter().filter_map(|(level, boards)| boards.first().map(|b| (*level, b.clone()))).collect();
    plan.level_plan = d.level_timings.clone();
    plan.final_level = d.final_levels.iter().max_by(|a, b| a.games.total_cmp(&b.games)).map(|l| l.level);
    plan.transitions = d
        .options
        .iter()
        .filter(|(level, _)| plan.final_level.is_none_or(|f| **level < f))
        .filter_map(|(level, boards)| boards.first().map(|b| (*level, b.clone())))
        .collect();
    for carry in &mut plan.carries {
        let mut alts: Vec<UnitBuild> = d.builds.get(&carry.unit).into_iter().flatten().filter(|b| !same_items(&b.items, &carry.best)).cloned().collect();
        alts.truncate(MAX_ALTERNATIVES);
        carry.alternatives = alts;
    }
    plan.threats = d.counters.iter().filter(|c| c.place_change > 0. && snapshot.comps.iter().any(|m| m.id == c.against)).take(MAX_THREATS).cloned().collect();
    plan
}

/// Same multiset of items, order ignored.
fn same_items(a: &[String], b: &[String]) -> bool {
    let mut a: Vec<&String> = a.iter().collect();
    let mut b: Vec<&String> = b.iter().collect();
    a.sort();
    b.sort();
    a == b
}

/// The player's own games on a comp (boards `match_meta_comp` assigns to it).
#[derive(Debug, Clone, Default)]
pub struct PersonalCompRecord {
    pub games: u32,
    pub avg_place: f64,
    /// 0..=100
    pub top4_rate: f64,
    /// Newest first, up to 10.
    pub recent: Vec<u8>,
}

/// `None` when the player has no game on this comp. `matches` newest first.
pub fn personal_record(snapshot: &MetaSnapshot, comp_index: usize, matches: &[PlayerMatch]) -> Option<PersonalCompRecord> {
    let places: Vec<u8> =
        matches.iter().filter(|m| (1..=8).contains(&m.placement) && match_meta_comp(snapshot, m) == Some(comp_index)).map(|m| m.placement).collect();
    if places.is_empty() {
        return None;
    }
    let n = places.len() as f64;
    Some(PersonalCompRecord {
        games: places.len() as u32,
        avg_place: places.iter().map(|&p| p as f64).sum::<f64>() / n,
        top4_rate: places.iter().filter(|&&p| p <= 4).count() as f64 / n * 100.,
        recent: places.into_iter().take(MAX_RECENT).collect(),
    })
}
