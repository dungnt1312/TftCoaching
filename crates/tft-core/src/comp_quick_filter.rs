//! Quick filters of the "Đội hình" hub: comps that use given champions / traits / items / held
//! components, by play style (reroll vs fast level), difficulty and whether they need unlockable
//! champions. Other pages send a seed filter here ("Đội hình dùng tướng này"). Pure.

use crate::meta_snapshot::{Difficulty, MetaComp, MetaSnapshot};

/// How a comp is levelled, from MetaTFT's levelling text: "lvl 5/6/7" (slow-roll at that level =
/// reroll), "Fast 8" / "Fast 9" and "Standard" (normal levelling) = levelling up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayStyle {
    Reroll,
    Fast,
}

impl PlayStyle {
    pub fn label(self) -> &'static str {
        match self {
            PlayStyle::Reroll => "Reroll",
            PlayStyle::Fast => "Lên cấp",
        }
    }
}

pub fn play_style(comp: &MetaComp) -> Option<PlayStyle> {
    let text = comp.levelling.as_deref()?.to_lowercase();
    if text.contains("reroll") || text.starts_with("lvl") {
        Some(PlayStyle::Reroll)
    } else if text.contains("fast") || text.contains("standard") {
        Some(PlayStyle::Fast)
    } else {
        None
    }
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
    /// Every completed item must be in a carry's build.
    pub items: Vec<String>,
    /// Held components: every one must be used by the comp's carry items.
    pub components: Vec<String>,
    /// Every augment must be among the comp's recommended augments. Those come from the comp's
    /// detail (loaded lazily), so this criterion is checked by `matches_augments`, not `matches`.
    pub augments: Vec<String>,
    pub style: Option<PlayStyle>,
    pub difficulty: Option<Difficulty>,
    pub unlock: UnlockFilter,
}

impl CompQuickFilter {
    pub fn is_empty(&self) -> bool {
        *self == CompQuickFilter::default()
    }

    /// The augment criterion against a comp's recommended augment ids; `None` = detail not loaded
    /// yet, which only passes while no augment is selected.
    pub fn matches_augments(&self, recommended: Option<&[String]>) -> bool {
        if self.augments.is_empty() {
            return true;
        }
        recommended.is_some_and(|ids| self.augments.iter().all(|a| ids.contains(a)))
    }

    pub fn matches(&self, snapshot: &MetaSnapshot, comp: &MetaComp) -> bool {
        if !self.units.iter().all(|u| comp.units.contains(u)) {
            return false;
        }
        if !self.traits.iter().all(|t| comp.traits.iter().any(|(id, tier)| id == t && *tier > 0)) {
            return false;
        }
        if !self.items.iter().all(|i| comp.carries.iter().any(|c| c.items.contains(i))) {
            return false;
        }
        if !self.components.is_empty() {
            let used = snapshot.component_priority(comp);
            if !self.components.iter().all(|c| used.iter().any(|(id, _)| id == c)) {
                return false;
            }
        }
        if self.style.is_some() && play_style(comp) != self.style {
            return false;
        }
        if self.difficulty.is_some() && comp.difficulty_level != self.difficulty {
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

#[cfg(test)]
mod augment_tests {
    use super::CompQuickFilter;

    #[test]
    fn augments_need_every_pick_and_a_loaded_detail() {
        let none = CompQuickFilter::default();
        assert!(none.matches_augments(None));
        let f = CompQuickFilter { augments: vec!["A".into(), "B".into()], ..Default::default() };
        assert!(!f.matches_augments(None));
        assert!(!f.matches_augments(Some(&["A".to_string()])));
        assert!(f.matches_augments(Some(&["B".to_string(), "C".to_string(), "A".to_string()])));
        assert!(!f.is_empty());
    }
}
