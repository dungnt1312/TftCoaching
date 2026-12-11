//! Icon pickers of the "Bộ lọc" panel: champions, completed items and augments as compact icon
//! tiles (name + details on hover, accent ring + check when picked). Any number of picks per row;
//! a comp must have every pick (board / carry builds / recommended augments). Candidates are only
//! what the meta comps actually use, so every tile can match something; augments come from the comp
//! details the page has already loaded (no extra MetaTFT requests). One search box filters all rows.

use super::quick_filter_state::toggle;
use crate::design_tokens::{radius, tokens};
use crate::entity_hover_card::with_card;
use crate::game_icons::{IconKind, game_icon};
use crate::screens::comps_screen::CompsScreen;
use gpui_kit::component::h_flex;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::BTreeSet;
use tft_core::comp_quick_filter::CompQuickFilter;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::text_search::normalize;

/// One icon picker row.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PickerKind {
    Units,
    Items,
    Augments,
}

impl PickerKind {
    pub fn label(self) -> &'static str {
        match self {
            PickerKind::Units => "Tướng",
            PickerKind::Items => "Trang bị",
            PickerKind::Augments => "Lõi",
        }
    }

    fn kind(self) -> IconKind {
        match self {
            PickerKind::Units => IconKind::Champion,
            PickerKind::Items => IconKind::Item,
            PickerKind::Augments => IconKind::Augment,
        }
    }

    /// Slot of this row's search box / query on `CompsScreen`.
    pub fn index(self) -> usize {
        match self {
            PickerKind::Units => 0,
            PickerKind::Items => 1,
            PickerKind::Augments => 2,
        }
    }

    /// Tile edge in px.
    fn tile(self) -> f32 {
        match self {
            PickerKind::Units => 32.,
            PickerKind::Items | PickerKind::Augments => 28.,
        }
    }

    /// The filter list this row edits.
    fn list(self, f: &mut CompQuickFilter) -> &mut Vec<String> {
        match self {
            PickerKind::Units => &mut f.units,
            PickerKind::Items => &mut f.items,
            PickerKind::Augments => &mut f.augments,
        }
    }

    pub fn picked(self, f: &CompQuickFilter) -> &[String] {
        match self {
            PickerKind::Units => &f.units,
            PickerKind::Items => &f.items,
            PickerKind::Augments => &f.augments,
        }
    }

    /// Dev aid: `TFT_COMPS_FILTER=open,...` opens the panel for screenshots.
    pub fn open_from_dev_env() -> bool {
        std::env::var("TFT_COMPS_FILTER").is_ok_and(|spec| spec.split(',').any(|p| p.trim().starts_with("open")))
    }
}

/// Display name of a pick.
pub fn pick_name(snapshot: &MetaSnapshot, kind: IconKind, id: &str) -> String {
    match kind {
        IconKind::Champion => snapshot.unit_name(id),
        IconKind::Trait => snapshot.trait_name(id),
        IconKind::Augment => snapshot.augment_name(id),
        _ => snapshot.item_name(id),
    }
}

impl CompsScreen {
    /// Ids a row offers, in display order (units by cost then name, the rest by name).
    fn picker_candidates(&self, snapshot: &MetaSnapshot, row: PickerKind) -> Vec<String> {
        let ids: BTreeSet<String> = match row {
            PickerKind::Units => snapshot.comps.iter().flat_map(|c| c.units.iter().cloned()).collect(),
            PickerKind::Items => snapshot.comps.iter().flat_map(|c| c.carries.iter().flat_map(|b| b.items.iter().cloned())).collect(),
            PickerKind::Augments => self.details.values().flat_map(|d| d.augments.iter().map(|a| a.id.clone())).collect(),
        };
        let mut ids: Vec<String> = ids.into_iter().collect();
        let kind = row.kind();
        ids.sort_by_cached_key(|id| {
            let cost = if row == PickerKind::Units { snapshot.unit_cost(id) } else { 0 };
            (cost, pick_name(snapshot, kind, id))
        });
        ids
    }

    /// Icon tile: accent ring + check badge when picked; hover shows the entity card.
    fn pick_tile(&self, snapshot: &MetaSnapshot, row: PickerKind, id: &str, picked: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        let target = id.to_string();
        let tile = div()
            .id(SharedString::from(format!("qf-pick-{row:?}-{id}")))
            .relative()
            .flex_none()
            .p(px(2.))
            .rounded(px(radius::MD))
            .border_2()
            .border_color(if picked { tk.accent_text } else { transparent_black() })
            .when(picked, |d| d.bg(tk.selected))
            .cursor_pointer()
            .hover(|s| s.bg(tk.hover))
            .child(game_icon(snapshot, row.kind(), id, row.tile(), cx))
            .when(picked, |d| {
                d.child(
                    div()
                        .absolute()
                        .top(px(-5.))
                        .right(px(-5.))
                        .size(px(14.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(tk.fb_blue)
                        .text_color(tk.white)
                        .child(crate::ui::ui_button::button_icon("check", 10.)),
                )
            })
            .on_click(cx.listener(move |this, _, _, cx| this.edit_quick_filter(cx, |f| toggle(row.list(f), &target))));
        with_card(tile, row.kind(), id)
    }

    /// Minimal search box of one picker row: icon + text on a hairline, no fill.
    pub(crate) fn render_pick_search(&self, row: PickerKind, cx: &App) -> Div {
        let tk = tokens(cx);
        h_flex()
            .w_full()
            .h(px(24.))
            .gap(px(4.))
            .px(px(6.))
            .items_center()
            .rounded(px(radius::MD))
            .border_1()
            .border_color(tk.border)
            .text_color(tk.text_tertiary)
            .child(crate::ui::ui_button::button_icon("search", 11.))
            .child(div().flex_1().min_w_0().text_size(px(crate::design_tokens::text_size::caption())).child(gpui_kit::component::input::Input::new(&self.picker_searches[row.index()]).appearance(false).h(px(22.))))
    }

    /// Tiles of one picker row matching that row's search (picked ones always stay visible).
    pub(crate) fn render_pick_row(&self, snapshot: &MetaSnapshot, row: PickerKind, cx: &mut Context<Self>) -> AnyElement {
        let picked = row.picked(&self.quick).to_vec();
        let query = &self.picker_queries[row.index()];
        let ids: Vec<String> = self
            .picker_candidates(snapshot, row)
            .into_iter()
            .filter(|id| query.is_empty() || picked.contains(id) || normalize(&pick_name(snapshot, row.kind(), id)).contains(query.as_str()))
            .collect();
        let tiles: Vec<Stateful<Div>> = ids.iter().map(|id| self.pick_tile(snapshot, row, id, picked.contains(id), cx)).collect();
        let tk = tokens(cx);
        let empty = tiles.is_empty();
        h_flex()
                .id(SharedString::from(format!("qf-pick-row-{row:?}")))
                .flex_wrap()
                .gap(px(2.))
                // Two rows of tiles, the rest scrolls (augments can be 100+).
                .max_h(px(2. * (row.tile() + 10.) + 2.))
                .overflow_y_scrollbar()
                .children(tiles)
                .when(empty, |d| {
                    let text = if query.is_empty() { "Đang tải lõi của các đội hình…" } else { "Không có kết quả." };
                    d.child(div().py(px(6.)).text_size(px(crate::design_tokens::text_size::caption())).text_color(tk.text_secondary).child(text))
                })
                .into_any_element()
    }
}
