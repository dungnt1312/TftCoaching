//! Aggregates for the "Người chơi" page over a filtered window of a player's own matches (like
//! MetaTFT's profile): placement spread, LP won/lost, average level and the most played champions,
//! traits and items with their average placement. Pure — the UI recomputes it per filter change.

use crate::player_profile::{NORMAL_QUEUE, PlayerMatch, RANKED_QUEUE};
use std::collections::HashMap;

/// Which queue's matches the page looks at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QueueFilter {
    #[default]
    All,
    Ranked,
    Normal,
}

impl QueueFilter {
    pub fn accepts(self, queue_id: u32) -> bool {
        match self {
            QueueFilter::All => true,
            QueueFilter::Ranked => queue_id == RANKED_QUEUE,
            QueueFilter::Normal => queue_id == NORMAL_QUEUE,
        }
    }
}

/// A trait counts as "played" from its 2nd breakpoint (MetaTFT's `_N` suffix is the 1-based
/// breakpoint reached) or when its last breakpoint is reached (single-breakpoint / unique traits);
/// a first-breakpoint splash of a bigger trait is noise.
const MIN_TRAIT_TIER: u8 = 2;

/// How one champion / trait / item did over the window.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EntityPlay {
    pub id: String,
    /// Matches it was on the board in (an item counted once per match).
    pub games: u32,
    pub avg_place: f64,
    /// 0..=100
    pub top4_rate: f64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlayerInsights {
    pub games: usize,
    pub avg_place: f64,
    /// 0..=100
    pub top4_rate: f64,
    pub win_rate: f64,
    /// Count per placement 1..=8.
    pub placements: [u32; 8],
    /// Sum of known ranked LP changes; `None` when no match in the window has one.
    pub lp_change: Option<i32>,
    pub avg_level: f64,
    /// Most played first (ties: better average placement first).
    pub champions: Vec<EntityPlay>,
    pub traits: Vec<EntityPlay>,
    pub items: Vec<EntityPlay>,
}

/// The newest `limit` matches (all when `None`) of the queue, newest first.
pub fn filter_matches(matches: &[PlayerMatch], queue: QueueFilter, limit: Option<usize>) -> Vec<&PlayerMatch> {
    matches.iter().filter(|m| queue.accepts(m.queue_id)).take(limit.unwrap_or(usize::MAX)).collect()
}

/// `breakpoint_count(trait id)` = how many breakpoints the trait has (from the meta snapshot),
/// `None` when unknown.
pub fn insights(matches: &[&PlayerMatch], breakpoint_count: &dyn Fn(&str) -> Option<usize>) -> PlayerInsights {
    let valid: Vec<&PlayerMatch> = matches.iter().copied().filter(|m| (1..=8).contains(&m.placement)).collect();
    if valid.is_empty() {
        return PlayerInsights::default();
    }
    let n = valid.len() as f64;
    let mut placements = [0u32; 8];
    let mut champions = Tally::default();
    let mut traits = Tally::default();
    let mut items = Tally::default();
    for m in &valid {
        placements[m.placement as usize - 1] += 1;
        let mut seen_units: Vec<&str> = Vec::new();
        let mut seen_items: Vec<&str> = Vec::new();
        for unit in &m.units {
            if !seen_units.contains(&unit.id.as_str()) {
                seen_units.push(&unit.id);
            }
            for item in &unit.items {
                if !seen_items.contains(&item.as_str()) {
                    seen_items.push(item);
                }
            }
        }
        seen_units.iter().for_each(|id| champions.add(id, m.placement));
        seen_items.iter().for_each(|id| items.add(id, m.placement));
        m.traits
            .iter()
            .filter(|(id, tier)| *tier >= MIN_TRAIT_TIER || breakpoint_count(id).is_some_and(|n| n > 0 && *tier as usize >= n))
            .for_each(|(id, _)| traits.add(id, m.placement));
    }
    let lp: Vec<i32> = valid.iter().filter_map(|m| m.lp_delta).collect();
    let levels: Vec<f64> = valid.iter().filter(|m| m.level > 0).map(|m| m.level as f64).collect();
    PlayerInsights {
        games: valid.len(),
        avg_place: valid.iter().map(|m| m.placement as f64).sum::<f64>() / n,
        top4_rate: placements[..4].iter().sum::<u32>() as f64 / n * 100.,
        win_rate: placements[0] as f64 / n * 100.,
        placements,
        lp_change: (!lp.is_empty()).then(|| lp.iter().sum()),
        avg_level: if levels.is_empty() { 0. } else { levels.iter().sum::<f64>() / levels.len() as f64 },
        champions: champions.finish(),
        traits: traits.finish(),
        items: items.finish(),
    }
}

/// id → (games, placement sum, top-4 count).
#[derive(Default)]
struct Tally(HashMap<String, (u32, u32, u32)>);

impl Tally {
    fn add(&mut self, id: &str, placement: u8) {
        let entry = self.0.entry(id.to_string()).or_default();
        entry.0 += 1;
        entry.1 += placement as u32;
        entry.2 += u32::from(placement <= 4);
    }

    fn finish(self) -> Vec<EntityPlay> {
        let mut rows: Vec<EntityPlay> = self
            .0
            .into_iter()
            .map(|(id, (games, sum, top4))| EntityPlay { id, games, avg_place: sum as f64 / games as f64, top4_rate: top4 as f64 / games as f64 * 100. })
            .collect();
        rows.sort_by(|a, b| b.games.cmp(&a.games).then(a.avg_place.total_cmp(&b.avg_place)).then_with(|| a.id.cmp(&b.id)));
        rows
    }
}
