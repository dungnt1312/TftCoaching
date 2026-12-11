//! State of the "Lọc đội hình" suggestion dropdown (MetaTFT parity): what the typed text matches
//! (comps, champions, traits, items, components, augments), the keyboard highlight, and applying a
//! pick (open the comp's "Triển khai" modal / add an entity chip to `CompQuickFilter`). Drawing lives in
//! `comp_search_dropdown.rs`; the matching and counting logic in `tft_core::comp_search_suggest`.

use crate::screens::comps_screen::CompsScreen;
use gpui_kit::*;
use tft_core::comp_quick_filter::CompQuickFilter;
use tft_core::comp_search_suggest::{EntityIndex, EntityKind, EntitySuggestion, Section, build_entity_index, suggest_comps, suggest_entities};
use tft_core::meta_snapshot::MetaSnapshot;

/// Suggestions per section.
const PER_SECTION: usize = 5;

#[derive(Clone, Debug, PartialEq)]
pub enum SuggestionRow {
    Comp { id: String, title: String, carry: Option<String>, avg_place: f64 },
    Entity(EntitySuggestion),
}

impl SuggestionRow {
    pub fn section(&self) -> Section {
        match self {
            SuggestionRow::Comp { .. } => Section::Comp,
            SuggestionRow::Entity(e) => e.kind.section(),
        }
    }
}

/// Position of row `highlight` among the dropdown's children (rows plus one header per section).
pub fn child_index(rows: &[SuggestionRow], highlight: usize) -> usize {
    let mut headers = 0;
    let mut last = None;
    for row in rows.iter().take(highlight + 1) {
        if last != Some(row.section()) {
            headers += 1;
            last = Some(row.section());
        }
    }
    highlight + headers
}

/// Highlight after moving `delta` rows (wraps around); `None` when there are no rows.
pub fn step_highlight(current: usize, delta: isize, len: usize) -> Option<usize> {
    (len > 0).then(|| (current as isize + delta).rem_euclid(len as isize) as usize)
}

#[derive(Default)]
pub struct SearchDropdown {
    /// The list is showing (closed by Esc / outside click / a pick; reopened by typing).
    pub open: bool,
    pub rows: Vec<SuggestionRow>,
    pub highlight: usize,
    pub scroll: ScrollHandle,
    /// Entities the meta comps use; rebuilt when the snapshot or the loaded details change.
    index: EntityIndex,
    index_key: (usize, usize),
    /// What `rows` was computed for.
    shown_query: String,
    shown_quick: CompQuickFilter,
    shown_index_key: (usize, usize),
}

impl SearchDropdown {
    pub fn visible(&self) -> bool {
        self.open && !self.rows.is_empty()
    }
}

impl CompsScreen {
    /// Recomputes the suggestions when the text, the quick filter or the data they depend on
    /// changed; typing (a new query) reopens the list and resets the highlight to the first row.
    pub(crate) fn refresh_search_dropdown(&mut self, snapshot: &std::rc::Rc<MetaSnapshot>) {
        let key = (std::rc::Rc::as_ptr(snapshot) as usize, self.details.len());
        if self.search_dd.index_key != key || (self.search_dd.index.is_empty() && !snapshot.comps.is_empty()) {
            let details = &self.details;
            self.search_dd.index = build_entity_index(snapshot, |c| details.get(&c.id).map(|d| d.augments.iter().map(|a| a.id.clone()).collect()));
            self.search_dd.index_key = key;
        }
        let dd = &self.search_dd;
        if dd.shown_query == self.query && dd.shown_quick == self.quick && dd.shown_index_key == key {
            return;
        }
        let typed_new = dd.shown_query != self.query;
        let rows = self.compute_suggestion_rows(snapshot);
        let dd = &mut self.search_dd;
        if typed_new {
            dd.open = !self.query.is_empty();
            dd.highlight = 0;
        }
        dd.highlight = dd.highlight.min(rows.len().saturating_sub(1));
        dd.rows = rows;
        dd.shown_query = self.query.clone();
        dd.shown_quick = self.quick.clone();
        dd.shown_index_key = key;
    }

    fn compute_suggestion_rows(&self, snapshot: &MetaSnapshot) -> Vec<SuggestionRow> {
        if self.query.is_empty() {
            return Vec::new();
        }
        let mut rows: Vec<SuggestionRow> = suggest_comps(snapshot, &self.query, PER_SECTION)
            .into_iter()
            .map(|i| {
                let c = &snapshot.comps[i];
                SuggestionRow::Comp { id: c.id.clone(), title: c.title.clone(), carry: c.carries.first().map(|b| b.unit.clone()).or_else(|| c.units.first().cloned()), avg_place: c.stats.avg_place }
            })
            .collect();
        let allowed: Vec<bool> = snapshot.comps.iter().map(|c| self.quick.is_empty() || self.passes_quick(snapshot, c)).collect();
        let quick = &self.quick;
        rows.extend(suggest_entities(&self.search_dd.index, &self.query, &allowed, PER_SECTION, |k, id| k.is_in(quick, id)).into_iter().map(SuggestionRow::Entity));
        rows
    }

    /// Up / Down while the list shows.
    pub(crate) fn move_search_highlight(&mut self, delta: isize, cx: &mut Context<Self>) {
        let dd = &mut self.search_dd;
        if let Some(next) = step_highlight(dd.highlight, delta, dd.rows.len()) {
            dd.highlight = next;
            dd.scroll.scroll_to_item(child_index(&dd.rows, next));
            cx.notify();
        }
    }

    pub(crate) fn set_search_highlight(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.search_dd.highlight != index {
            self.search_dd.highlight = index;
            cx.notify();
        }
    }

    pub(crate) fn close_search_dropdown(&mut self, cx: &mut Context<Self>) -> bool {
        let was_open = std::mem::take(&mut self.search_dd.open);
        if was_open {
            cx.notify();
        }
        was_open
    }

    /// Enter / click: a comp opens its "Triển khai" modal, an entity becomes a removable filter chip, the
    /// typed text is cleared. Keyboard focus stays in the search box.
    pub(crate) fn apply_search_row(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.search_dd.rows.get(index).cloned() else { return };
        self.search_dd.open = false;
        match row {
            SuggestionRow::Comp { id, .. } => self.open_comp(id, cx),
            SuggestionRow::Entity(e) => {
                // Empty the box right now (not on the next render): the typed text must not keep
                // filtering the list on top of the new chip ("báo o" + chip Báo Oán = no results).
                self.search.update(cx, |input, cx| input.set_value("", window, cx));
                self.query.clear();
                self.search_dd.open = false;
                self.edit_quick_filter(cx, |f| e.kind.add_to(f, &e.id));
            }
        }
        self.focus_search_quiet(window, cx);
        cx.notify();
    }

    /// Backspace in an empty box: drops the last entity chip. False when there was none.
    pub(crate) fn remove_last_entity_chip(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.quick.units.is_empty() || !self.quick.traits.is_empty() || !self.quick.items.is_empty() || !self.quick.components.is_empty() || !self.quick.augments.is_empty() {
            self.edit_quick_filter(cx, |f| {
                EntityKind::pop_last(f);
            });
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::{SuggestionRow, child_index, step_highlight};
    use tft_core::comp_search_suggest::{EntityKind, EntitySuggestion};

    fn comp(id: &str) -> SuggestionRow {
        SuggestionRow::Comp { id: id.into(), title: id.into(), carry: None, avg_place: 4. }
    }

    fn unit(id: &str) -> SuggestionRow {
        SuggestionRow::Entity(EntitySuggestion { kind: EntityKind::Unit, id: id.into(), name: id.into(), comps: 1 })
    }

    #[test]
    fn highlight_wraps_both_ways() {
        assert_eq!(step_highlight(0, 1, 3), Some(1));
        assert_eq!(step_highlight(2, 1, 3), Some(0));
        assert_eq!(step_highlight(0, -1, 3), Some(2));
        assert_eq!(step_highlight(0, 1, 0), None);
    }

    #[test]
    fn child_index_counts_one_header_per_section() {
        let rows = [comp("a"), comp("b"), unit("u")];
        assert_eq!(child_index(&rows, 0), 1);
        assert_eq!(child_index(&rows, 1), 2);
        assert_eq!(child_index(&rows, 2), 4);
    }
}
