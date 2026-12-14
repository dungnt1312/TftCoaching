//! Quick filters of the "Đội hình" hub: comps that use given champions / traits / items / held
//! components / augments, by tier, levelling plan, difficulty and whether they need unlockable
//! champions. Other pages send a seed filter here ("Đội hình dùng tướng này"). Pure.
//!
//! Entities narrow down (a comp needs every pick); tier, levelling and difficulty are properties a
//! comp has only one of, so several picks there mean "one of these".

use crate::comp_filter_facts::CompFacts;
use crate::meta_snapshot::{CompTier, Difficulty, MetaComp, MetaSnapshot};

/// The levelling texts the comps of this snapshot use ("lvl 6", "Fast 8", "Standard"), slow-roll
/// plans first. Read from the data, so a new set's plans show up on their own.
pub fn levelling_plans(snapshot: &MetaSnapshot) -> Vec<String> {
    let mut plans: Vec<String> = snapshot.comps.iter().filter_map(|c| c.levelling.clone()).filter(|l| !l.trim().is_empty()).collect();
    plans.sort_by_cached_key(|l| {
        let text = l.to_lowercase();
        let group = if text.starts_with("lvl") || text.contains("reroll") { 0 } else if text.contains("fast") { 1 } else { 2 };
        (group, text)
    });
    plans.dedup();
    plans
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UnlockFilter {
    #[default]
    Any,
    /// Only comps whose units are all in the shop from the start.
    NoLocked,
    /// Only comps with at least one unit to unlock.
    HasLocked,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct CompQuickFilter {
    /// Every unit must be on the comp's final board.
    pub units: Vec<String>,
    /// Every trait must be active on the comp.
    pub traits: Vec<String>,
    /// Every item must be one the comp uses (`CompFacts::items`).
    pub items: Vec<String>,
    /// Held components: every one must be used by the comp's carry items.
    pub components: Vec<String>,
    /// Every augment must fit the comp (`CompFacts::augments`).
    pub augments: Vec<String>,
    /// One of these tiers (empty = any).
    pub tiers: Vec<CompTier>,
    /// One of these levelling texts, as in `MetaComp::levelling` (empty = any).
    pub levelling: Vec<String>,
    /// One of these difficulties (empty = any).
    pub difficulty: Vec<Difficulty>,
    pub unlock: UnlockFilter,
}

impl CompQuickFilter {
    pub fn is_empty(&self) -> bool {
        *self == CompQuickFilter::default()
    }

    /// The filter on snapshot data alone: items are the carries' main builds only.
    pub fn matches(&self, snapshot: &MetaSnapshot, comp: &MetaComp) -> bool {
        let facts = CompFacts { items: comp.carries.iter().flat_map(|c| c.items.iter().cloned()).collect(), ..Default::default() };
        self.matches_facts(snapshot, comp, &facts)
    }

    pub fn matches_facts(&self, snapshot: &MetaSnapshot, comp: &MetaComp, facts: &CompFacts) -> bool {
        if !self.units.iter().all(|u| comp.units.contains(u)) {
            return false;
        }
        if !self.traits.iter().all(|t| comp.traits.iter().any(|(id, tier)| id == t && *tier > 0)) {
            return false;
        }
        if !self.items.iter().all(|i| facts.items.contains(i)) || !self.augments.iter().all(|a| facts.augments.contains(a)) {
            return false;
        }
        if !self.components.is_empty() {
            let used = snapshot.component_priority(comp);
            if !self.components.iter().all(|c| used.iter().any(|(id, _)| id == c)) {
                return false;
            }
        }
        if !self.tiers.is_empty() && !self.tiers.contains(&comp.tier) {
            return false;
        }
        if !self.levelling.is_empty() && !comp.levelling.as_ref().is_some_and(|l| self.levelling.contains(l)) {
            return false;
        }
        if !self.difficulty.is_empty() && !comp.difficulty_level.is_some_and(|d| self.difficulty.contains(&d)) {
            return false;
        }
        let has_locked = comp.units.iter().any(|u| snapshot.units.get(u).is_some_and(|i| i.unlock.is_some()));
        match self.unlock {
            UnlockFilter::Any => true,
            UnlockFilter::NoLocked => !has_locked,
            UnlockFilter::HasLocked => has_locked,
        }
    }
}
