//! State of the "Đội hình" quick filter: what each comp can match (`CompFacts`), and the edits from
//! the panel, the chips and other pages. Every edit rebuilds the cached list
//! (`rebuild_view`) and keeps a visible comp selected.

use crate::screens::comps_screen::CompsScreen;
use gpui_kit::*;
use tft_core::comp_filter_facts::{augment_mentions, comp_facts};
use tft_core::comp_quick_filter::{CompQuickFilter, UnlockFilter};
use tft_core::meta_snapshot::{CompTier, Difficulty, MetaComp, MetaSnapshot};

/// Dev aid (screenshots): `TFT_COMPS_FILTER=unit:DA_Jinx19,trait:X,item:Y,comp:Z,aug:W,tier:S,
/// plan:Fast 8,diff:easy|medium|hard,unlock:none|has` pre-applies a filter on the first snapshot.
pub fn dev_filter_from_env() -> CompQuickFilter {
    let mut f = CompQuickFilter::default();
    let Ok(spec) = std::env::var("TFT_COMPS_FILTER") else { return f };
    for part in spec.split(',').filter_map(|p| p.split_once(':')) {
        match part {
            ("unit", id) => f.units.push(id.into()),
            ("trait", id) => f.traits.push(id.into()),
            ("item", id) => f.items.push(id.into()),
            ("comp", id) => f.components.push(id.into()),
            ("aug", id) => f.augments.push(id.into()),
            ("tier", letter) => f.tiers.extend([CompTier::S, CompTier::A, CompTier::B, CompTier::C].into_iter().filter(|t| t.letter() == letter)),
            ("plan", text) => f.levelling.push(text.into()),
            ("diff", "easy") => f.difficulty.push(Difficulty::Easy),
            ("diff", "medium") => f.difficulty.push(Difficulty::Medium),
            ("diff", "hard") => f.difficulty.push(Difficulty::Hard),
            ("unlock", "none") => f.unlock = UnlockFilter::NoLocked,
            ("unlock", "has") => f.unlock = UnlockFilter::HasLocked,
            _ => {}
        }
    }
    f
}

/// Number of active quick-filter criteria (seeds count one each).
pub fn active_count(q: &CompQuickFilter) -> usize {
    q.tiers.len()
        + q.levelling.len()
        + q.difficulty.len()
        + usize::from(q.unlock != UnlockFilter::Any)
        + q.components.len()
        + q.units.len()
        + q.traits.len()
        + q.items.len()
        + q.augments.len()
}

impl CompsScreen {
    /// Recomputes what every comp can match (new snapshot).
    pub(crate) fn rebuild_facts(&mut self, snapshot: &MetaSnapshot) {
        self.facts_revision += 1;
        self.augment_mentions = augment_mentions(snapshot);
        self.facts = snapshot.comps.iter().map(|c| (c.id.clone(), comp_facts(snapshot, &self.augment_mentions, c, self.details.get(&c.id).map(|d| &**d)))).collect();
    }

    /// A comp's detail arrived: its items and augments are now complete.
    pub(crate) fn refresh_facts_of(&mut self, id: &str) {
        let Some(snapshot) = self.snapshot.clone() else { return };
        self.facts_revision += 1;
        if let Some(comp) = snapshot.comps.iter().find(|c| c.id == id) {
            self.facts.insert(id.to_string(), comp_facts(&snapshot, &self.augment_mentions, comp, self.details.get(id).map(|d| &**d)));
        }
        if !self.quick.augments.is_empty() || !self.quick.items.is_empty() {
            self.rebuild_view();
        }
    }

    /// The whole quick filter for one comp.
    pub(crate) fn passes_quick(&self, snapshot: &MetaSnapshot, comp: &MetaComp) -> bool {
        match self.facts.get(&comp.id) {
            Some(facts) => self.quick.matches_facts(snapshot, comp, facts),
            None => self.quick.matches(snapshot, comp),
        }
    }

    /// Per `snapshot.comps` entry: passes the current filter and the page's search text (what a
    /// further pick is counted against; picks also list situational comps, see `rebuild_view`).
    pub(crate) fn allowed_comps(&self, snapshot: &MetaSnapshot) -> Vec<bool> {
        snapshot.comps.iter().zip(&self.search_index).map(|(c, key)| (self.query.is_empty() || key.matches_word_starts(&self.query)) && self.passes_quick(snapshot, c)).collect()
    }

    /// Comps whose detail is still being prefetched.
    pub(crate) fn details_pending(&self, snapshot: &MetaSnapshot) -> usize {
        if self.prefetching { snapshot.comps.iter().filter(|c| !self.details.contains_key(&c.id)).count() } else { 0 }
    }

    /// Applies `edit` to the quick filter, rebuilds the list and keeps the selection visible.
    pub(crate) fn edit_quick_filter(&mut self, cx: &mut Context<Self>, edit: impl FnOnce(&mut CompQuickFilter)) {
        edit(&mut self.quick);
        self.rebuild_view();
        let Some(snapshot) = self.snapshot.clone() else { return };
        let listed = |id: &String| self.view.iter().any(|&i| &snapshot.comps[i].id == id);
        if !self.selected.as_ref().is_some_and(listed) && let Some(&first) = self.view.first() {
            self.select_quietly(snapshot.comps[first].id.clone(), cx);
        }
        // Follow the selected row when it is still listed; otherwise the list starts over.
        let target = self.selected.as_deref().and_then(|id| self.view.iter().position(|&i| snapshot.comps[i].id == id)).or((!self.view.is_empty()).then_some(0));
        if let Some(pos) = target {
            self.list_scroll.scroll_to_top_of_item(pos);
        }
        cx.notify();
    }

    /// Cross-link / palette target: replace the filter, clear the search, select the best match.
    pub fn apply_quick_filter(&mut self, filter: CompQuickFilter, cx: &mut Context<Self>) {
        self.quick = filter;
        self.tab = super::my_comps_tab::CompsTab::Meta;
        self.query.clear();
        self.clear_search = true;
        self.rebuild_view();
        // Rare comps are hidden by default: show them when they are the only matches.
        if self.view.is_empty() && !self.show_situational {
            self.show_situational = true;
            self.rebuild_view();
        }
        if let Some(snapshot) = self.snapshot.clone() && let Some(&first) = self.view.first() {
            self.select_quietly(snapshot.comps[first].id.clone(), cx);
            self.list_scroll.scroll_to_top_of_item(0);
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::active_count;
    use tft_core::comp_quick_filter::CompQuickFilter;
    use tft_core::meta_snapshot::CompTier;

    #[test]
    fn active_count_sums_criteria() {
        let mut f = CompQuickFilter::default();
        assert_eq!(active_count(&f), 0);
        f.tiers = vec![CompTier::S, CompTier::A];
        f.levelling.push("Fast 8".into());
        f.units.push("u".into());
        f.components.push("c".into());
        assert_eq!(active_count(&f), 5);
    }
}
