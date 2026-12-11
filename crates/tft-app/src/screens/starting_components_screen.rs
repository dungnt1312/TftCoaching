//! "Đồ khởi đầu" page: pick the item components you hold and see which comps use them best
//! (ranking lives in `tft_core::starting_components_finder`). Results are cached and recomputed
//! only when the held list or the snapshot changes.

use gpui_kit::component::scroll::ScrollableElement as _;
use crate::design_tokens::tokens;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::HashSet;
use std::rc::Rc;
use tft_core::meta_snapshot::{ItemKind, MetaSnapshot};
use tft_core::starting_components_finder::{CompMatch, craftable_from, find_comps};

#[path = "starting_components/mod.rs"]
mod starting_components;

use starting_components::MAX_HELD;

/// How many result cards are shown.
const MAX_RESULTS: usize = 12;

pub struct StartingComponentsScreen {
    snapshot: Option<Rc<MetaSnapshot>>,
    /// Pickable components (those used by at least one recipe), sorted by name.
    components: Vec<String>,
    /// Held component ids, duplicates allowed, in click order.
    held: Vec<String>,
    /// Cached ranking for `held` (top `MAX_RESULTS`).
    matches: Vec<CompMatch>,
    /// Cached "Ghép được" items for `held`.
    crafts: Vec<String>,
}

impl StartingComponentsScreen {
    pub fn new(_window: &mut Window, _cx: &mut Context<Self>) -> Self {
        Self { snapshot: None, components: Vec::new(), held: Vec::new(), matches: Vec::new(), crafts: Vec::new() }
    }

    pub fn set_snapshot(&mut self, snapshot: Rc<MetaSnapshot>, cx: &mut Context<Self>) {
        let used: HashSet<&str> =
            snapshot.items.values().filter(|i| i.kind == ItemKind::Completed && i.recipe.len() == 2).flat_map(|i| i.recipe.iter().map(String::as_str)).collect();
        self.components = snapshot.items_of_kind(ItemKind::Component).into_iter().filter(|c| used.contains(c)).map(str::to_string).collect();
        // A new season may drop components: keep only ids that still exist.
        let known: HashSet<&String> = self.components.iter().collect();
        self.held.retain(|id| known.contains(id));
        self.snapshot = Some(snapshot);
        self.recompute();
        cx.notify();
    }

    /// No search box on this page.
    pub fn focus_search(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
    }

    fn recompute(&mut self) {
        let Some(snapshot) = &self.snapshot else { return };
        self.matches = find_comps(snapshot, &self.held);
        self.matches.truncate(MAX_RESULTS);
        self.crafts = craftable_from(snapshot, &self.held);
    }

    fn add_component(&mut self, id: String, cx: &mut Context<Self>) {
        if self.held.len() < MAX_HELD {
            self.held.push(id);
            self.recompute();
            cx.notify();
        }
    }

    /// Removes one copy of `id`.
    fn remove_component(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(pos) = self.held.iter().position(|h| h == id) {
            self.held.remove(pos);
            self.recompute();
            cx.notify();
        }
    }

    fn clear(&mut self, cx: &mut Context<Self>) {
        self.held.clear();
        self.recompute();
        cx.notify();
    }
}

impl Render for StartingComponentsScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let Some(snapshot) = self.snapshot.clone() else {
            return div().size_full().p(px(24.)).text_color(tk.text_secondary).child("Đang tải dữ liệu...").into_any_element();
        };
        let picker = starting_components::picker(self, &snapshot, cx);
        let held = starting_components::held_row(self, &snapshot, cx);
        let crafts = (!self.crafts.is_empty()).then(|| starting_components::craft_strip(self, &snapshot, cx));
        let cards: Vec<_> = self.matches.iter().map(|m| starting_components::result_card(&snapshot, m, cx)).collect();
        v_flex()
            .id("starting-components-screen")
            .size_full()
            .overflow_y_scrollbar()
            .pr(px(crate::ui::ui_layout::SCROLL_GUTTER))
            .gap(px(14.))
            .child(div().flex_none().child(crate::ui::ui_layout::section_title("Mảnh đồ đang có (tối đa 6)", None, cx)))
            .child(div().flex_none().child(picker))
            .child(div().flex_none().child(held))
            .when_some(starting_components::open_in_comps_button(self, cx), |d, b| d.child(div().flex_none().child(b)))
            .when_some(crafts, |d, c| d.child(div().flex_none().child(c)))
            .when(!cards.is_empty(), |d| d.child(div().flex_none().child(crate::ui::ui_layout::section_title("Đội hình phù hợp nhất", None, cx))))
            .children(cards)
            .into_any_element()
    }
}
