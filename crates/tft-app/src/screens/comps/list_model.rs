//! Cached, filtered and sorted comp list: rebuilt only when the snapshot, search text, sort key,
//! quick filter, sort direction or the "Tình huống" toggle changes (never per frame).

use crate::screens::comps_screen::CompsScreen;
use std::cmp::Ordering;
use tft_core::meta_snapshot::{MetaComp, MetaSnapshot};
use tft_core::text_search::SearchKey;

/// Sort options of the comp list.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    AvgPlace,
    Top4,
    Win,
    PickRate,
}

impl SortKey {
    pub const ALL: [SortKey; 4] = [SortKey::AvgPlace, SortKey::Top4, SortKey::Win, SortKey::PickRate];

    pub fn label(self) -> &'static str {
        match self {
            SortKey::AvgPlace => "Hạng TB",
            SortKey::Top4 => "Top 4",
            SortKey::Win => "Tỉ lệ thắng",
            SortKey::PickRate => "Tỉ lệ chọn",
        }
    }

    /// Lower is better for the average place; the rates sort high to low.
    fn compare(self, a: &MetaComp, b: &MetaComp) -> Ordering {
        match self {
            SortKey::AvgPlace => a.stats.avg_place.total_cmp(&b.stats.avg_place),
            SortKey::Top4 => b.stats.top4.total_cmp(&a.stats.top4),
            SortKey::Win => b.stats.win.total_cmp(&a.stats.win),
            SortKey::PickRate => b.pick_rate.total_cmp(&a.pick_rate),
        }
    }
}

/// Every name a comp can be found by (title, units, carry items, traits), normalized once.
pub fn search_key(snapshot: &MetaSnapshot, comp: &MetaComp) -> SearchKey {
    let mut parts = vec![comp.title.clone()];
    parts.extend(comp.units.iter().map(|u| snapshot.unit_name(u)));
    parts.extend(comp.carries.iter().flat_map(|c| c.items.iter()).map(|i| snapshot.item_name(i)));
    parts.extend(comp.traits.iter().map(|(t, _)| snapshot.trait_name(t)));
    SearchKey::new(parts.iter().map(String::as_str))
}

impl CompsScreen {
    /// Rebuilds `view` (indices into `snapshot.comps`). While searching, situational comps are
    /// included too: you asked for that name, so hiding it would look like a bug. The same holds
    /// for a picked champion / trait / item / component / augment chip, so typing "ashe" and
    /// picking the Ashe chip list the same comps.
    pub(crate) fn rebuild_view(&mut self) {
        let Some(snapshot) = &self.snapshot else {
            self.view.clear();
            return;
        };
        let q = &self.quick;
        let picked = !(q.units.is_empty() && q.traits.is_empty() && q.items.is_empty() && q.components.is_empty() && q.augments.is_empty());
        let searching = !self.query.is_empty() || picked;
        let mut view: Vec<usize> = (0..snapshot.comps.len())
            .filter(|&i| {
                let comp = &snapshot.comps[i];
                (self.query.is_empty() || self.search_index[i].matches_word_starts(&self.query))
                    && (self.quick.is_empty() || self.passes_quick(snapshot, comp))
            })
            .collect();
        // Hide situational comps, unless only they pass a tier / levelling / difficulty filter.
        if !(self.show_situational || searching) && (self.quick.is_empty() || view.iter().any(|&i| !snapshot.comps[i].situational)) {
            view.retain(|&i| !snapshot.comps[i].situational);
        }
        let sort = self.sort;
        // Stable sort keeps the snapshot's average-place order between equal keys.
        view.sort_by(|&a, &b| sort.compare(&snapshot.comps[a], &snapshot.comps[b]));
        if self.sort_reversed {
            view.reverse();
        }
        self.view = view;
    }
}
