//! State changes of the "Đội hình" quick filter (play style, difficulty, unlock, held components,
//! unit / trait / item seeds sent from other pages). Every edit rebuilds the cached list
//! (`rebuild_view`) and keeps a visible comp selected.

use crate::screens::comps_screen::CompsScreen;
use gpui_kit::*;
use tft_core::comp_quick_filter::{CompQuickFilter, PlayStyle, UnlockFilter};
use tft_core::meta_snapshot::Difficulty;

/// Adds `id` to the list, or removes it when already there.
pub fn toggle(list: &mut Vec<String>, id: &str) {
    match list.iter().position(|x| x == id) {
        Some(pos) => {
            list.remove(pos);
        }
        None => list.push(id.to_string()),
    }
}

/// Dev aid (screenshots): `TFT_COMPS_FILTER=unit:DA_Jinx19,trait:X,item:Y,comp:Z,style:reroll|fast,
/// diff:easy|medium|hard,unlock:none|has` pre-applies a filter on the first snapshot.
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
            ("style", "reroll") => f.style = Some(PlayStyle::Reroll),
            ("style", "fast") => f.style = Some(PlayStyle::Fast),
            ("diff", "easy") => f.difficulty = Some(Difficulty::Easy),
            ("diff", "medium") => f.difficulty = Some(Difficulty::Medium),
            ("diff", "hard") => f.difficulty = Some(Difficulty::Hard),
            ("unlock", "none") => f.unlock = UnlockFilter::NoLocked,
            ("unlock", "has") => f.unlock = UnlockFilter::HasLocked,
            _ => {}
        }
    }
    f
}

/// Number of active quick-filter criteria (seeds count one each).
pub fn active_count(q: &CompQuickFilter) -> usize {
    usize::from(q.style.is_some())
        + usize::from(q.difficulty.is_some())
        + usize::from(q.unlock != UnlockFilter::Any)
        + q.components.len()
        + q.units.len()
        + q.traits.len()
        + q.items.len()
        + q.augments.len()
}

impl CompsScreen {
    /// The whole quick filter for one comp, the augment criterion included (from its loaded detail).
    pub(crate) fn passes_quick(&self, snapshot: &tft_core::meta_snapshot::MetaSnapshot, comp: &tft_core::meta_snapshot::MetaComp) -> bool {
        let recommended: Option<Vec<String>> = self.details.get(&comp.id).map(|d| d.augments.iter().map(|a| a.id.clone()).collect());
        self.quick.matches(snapshot, comp) && self.quick.matches_augments(recommended.as_deref())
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
    use super::{active_count, toggle};
    use tft_core::comp_quick_filter::{CompQuickFilter, PlayStyle};

    #[test]
    fn toggle_adds_then_removes() {
        let mut list = vec!["a".to_string()];
        toggle(&mut list, "b");
        assert_eq!(list, ["a", "b"]);
        toggle(&mut list, "a");
        assert_eq!(list, ["b"]);
    }

    #[test]
    fn active_count_sums_criteria() {
        let mut f = CompQuickFilter::default();
        assert_eq!(active_count(&f), 0);
        f.style = Some(PlayStyle::Reroll);
        f.units.push("u".into());
        f.components.push("c".into());
        assert_eq!(active_count(&f), 3);
    }
}
