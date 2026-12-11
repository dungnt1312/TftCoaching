//! Keyboard + click navigation of the comps list: Up/Down move the selection through the filtered
//! list, Enter (or Shift+Enter, or a click) opens the selected comp's "Triển khai" modal.

use crate::screens::comps_screen::CompsScreen;
use gpui_kit::*;

/// New index after moving `delta` rows in a list of `len`; no selection yet => the first row.
pub fn step_index(current: Option<usize>, delta: isize, len: usize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    Some(match current {
        None => 0,
        Some(cur) => (cur as isize + delta).clamp(0, len as isize - 1) as usize,
    })
}

impl CompsScreen {
    /// Position of `id` in the filtered list.
    fn view_position(&self, id: &str) -> Option<usize> {
        let snapshot = self.snapshot.as_ref()?;
        self.view.iter().position(|&i| snapshot.comps[i].id == id)
    }

    /// Selects `id` (keyboard cursor) without opening it.
    pub(crate) fn select_quietly(&mut self, id: String, cx: &mut Context<Self>) {
        if self.selected.as_ref() != Some(&id) {
            self.selected = Some(id);
            cx.notify();
        }
    }

    /// Selects `id` and brings its row into view without moving the list otherwise.
    pub(crate) fn select_and_reveal(&mut self, id: String, cx: &mut Context<Self>) {
        if let Some(pos) = self.view_position(&id) {
            self.list_scroll.scroll_to_item(pos);
        }
        self.selected = Some(id);
        cx.notify();
    }

    /// Row click / Enter / a picked comp suggestion: select the row and open its "Triển khai" modal.
    pub(crate) fn open_comp(&mut self, id: String, cx: &mut Context<Self>) {
        self.select_and_reveal(id.clone(), cx);
        crate::app_navigation::navigate(crate::app_navigation::NavTarget::Comp(id), cx);
    }

    /// Esc from anywhere on the page: closes the innermost open layer (search suggestions, sort list,
    /// data dropdown). False when nothing was open.
    pub(crate) fn close_topmost_layer(&mut self, cx: &mut Context<Self>) -> bool {
        if self.search_dd.visible() {
            self.search_dd.open = false;
        } else if self.sort_open {
            self.sort_open = false;
        } else if self.data_menu.is_some() {
            self.data_menu = None;
        } else {
            return false;
        }
        cx.notify();
        true
    }

    /// Enter / Shift+Enter in the search box: open the selected comp (only if it is listed).
    pub(crate) fn open_selected(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.listed_selection() {
            self.open_comp(id, cx);
        }
    }

    /// The selected comp when it is actually listed (an empty filter result keeps the old
    /// selection, which must not act).
    pub(crate) fn listed_selection(&self) -> Option<String> {
        self.selected.clone().filter(|id| self.view_position(id).is_some())
    }

    /// Up / Down in the search box: move the selected comp within the filtered list.
    pub(crate) fn move_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Some(snapshot) = self.snapshot.clone() else { return };
        let pos = self.selected.as_deref().and_then(|id| self.view_position(id));
        let Some(next) = step_index(pos, delta, self.view.len()) else { return };
        let id = snapshot.comps[self.view[next]].id.clone();
        self.select_quietly(id, cx);
        self.list_scroll.scroll_to_item(next);
        cx.notify();
    }

    /// After the search text changed: a non-empty query makes the best match the selected comp,
    /// so Enter follows what the owner typed.
    pub(crate) fn select_top_match(&mut self, cx: &mut Context<Self>) {
        let Some(snapshot) = self.snapshot.clone() else { return };
        if self.query.is_empty() {
            return;
        }
        if let Some(&first) = self.view.first() {
            self.select_quietly(snapshot.comps[first].id.clone(), cx);
            self.list_scroll.scroll_to_top_of_item(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::step_index;

    #[test]
    fn step_index_clamps_and_starts_at_first() {
        assert_eq!(step_index(None, 1, 5), Some(0));
        assert_eq!(step_index(None, -1, 5), Some(0));
        assert_eq!(step_index(Some(2), 1, 5), Some(3));
        assert_eq!(step_index(Some(4), 1, 5), Some(4));
        assert_eq!(step_index(Some(0), -1, 5), Some(0));
        assert_eq!(step_index(Some(3), 1, 0), None);
    }
}
