//! Lower half of the "Bộ lọc" panel: tabs Tướng / Tộc/Hệ / Trang bị / Lõi, one search box over all
//! of them, and the choices in labelled groups (`tft_core::comp_filter_facets`). Champions and items
//! are icon tiles; traits and augments, whose icons look alike, carry their name and comp count.
//! A comp must have every pick; a choice no remaining comp has is dimmed and cannot be picked.

use crate::design_tokens::{radius, text_size, tokens};
use crate::entity_hover_card::with_card;
use crate::game_icons::{IconKind, game_icon};
use crate::screens::comps_screen::CompsScreen;
use crate::ui::ui_button::button_icon;
use crate::ui::ui_layout::{underline_tab, underline_tab_strip};
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::comp_filter_facets::{Facet, FacetGroup, facet_groups};
use tft_core::comp_quick_filter::CompQuickFilter;
use tft_core::comp_search_suggest::{EntityKind, Section};
use tft_core::meta_snapshot::MetaSnapshot;

/// Tabs of the picker, in order.
const TABS: [Section; 4] = [Section::Unit, Section::Trait, Section::Item, Section::Augment];
/// Width of the group label column.
const GROUP_LABEL_W: f32 = 96.;
const UNIT_TILE: f32 = 36.;
const ITEM_TILE: f32 = 32.;

/// Display name of a pick.
pub fn pick_name(snapshot: &MetaSnapshot, kind: IconKind, id: &str) -> String {
    match kind {
        IconKind::Champion => snapshot.unit_name(id),
        IconKind::Trait => snapshot.trait_name(id),
        IconKind::Augment => snapshot.augment_name(id),
        _ => snapshot.item_name(id),
    }
}

fn icon_kind(kind: EntityKind) -> IconKind {
    match kind {
        EntityKind::Unit => IconKind::Champion,
        EntityKind::Trait => IconKind::Trait,
        EntityKind::Item | EntityKind::Component => IconKind::Item,
        EntityKind::Augment => IconKind::Augment,
    }
}

/// Picks made in one tab.
fn picked_in(section: Section, q: &CompQuickFilter) -> usize {
    match section {
        Section::Comp => 0,
        Section::Unit => q.units.len(),
        Section::Trait => q.traits.len(),
        Section::Item => q.items.len() + q.components.len(),
        Section::Augment => q.augments.len(),
    }
}

/// Group label while searching, when groups of every tab are listed together.
fn search_label(group: &FacetGroup) -> String {
    match group.section {
        Section::Unit => format!("Tướng {}", group.label),
        Section::Augment => format!("Lõi {}", group.label),
        _ => group.label.clone(),
    }
}

/// Dev aid (screenshots): `TFT_COMPS_FILTER_TAB=unit|trait|item|augment`.
pub fn tab_from_dev_env() -> Section {
    match std::env::var("TFT_COMPS_FILTER_TAB").as_deref() {
        Ok("trait") => Section::Trait,
        Ok("item") => Section::Item,
        Ok("augment") => Section::Augment,
        _ => Section::Unit,
    }
}

impl CompsScreen {
    /// Tab strip with the search box at its right end. Choosing a tab ends a running search.
    pub(crate) fn render_picker_tabs(&self, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let searching = !self.filter_query.is_empty();
        let tabs = TABS.map(|section| {
            let label = match picked_in(section, &self.quick) {
                0 => section.label().to_string(),
                n => format!("{} ({n})", section.label()),
            };
            underline_tab(SharedString::from(format!("qf-tab-{section:?}")), label, !searching && self.filter_tab == section, cx).on_click(cx.listener(move |this, _, window, cx| {
                this.filter_tab = section;
                this.filter_search.update(cx, |input, cx| input.set_value("", window, cx));
                cx.notify();
            }))
        });
        let search = h_flex()
            .flex_none()
            .w(px(240.))
            .h(px(28.))
            .mb(px(6.))
            .gap(px(4.))
            .px(px(8.))
            .items_center()
            .rounded(px(radius::MD))
            .border_1()
            .border_color(tk.border)
            .text_color(tk.text_secondary)
            .child(button_icon("search", 13.))
            .child(div().flex_1().min_w_0().child(Input::new(&self.filter_search).appearance(false).h(px(26.))));
        underline_tab_strip(cx).children(tabs).child(div().flex_1()).child(search)
    }

    /// The open tab's groups, or every tab's matches while searching.
    pub(crate) fn render_picker_body(&self, snapshot: &MetaSnapshot, max_h: f32, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let allowed = self.allowed_comps(snapshot);
        let query = self.filter_query.as_str();
        let searching = !query.is_empty();
        let sections: &[Section] = if searching { &TABS } else { std::slice::from_ref(&self.filter_tab) };
        let groups: Vec<FacetGroup> = sections.iter().flat_map(|&s| facet_groups(snapshot, self.search_dd.index(), s, &allowed, query)).collect();
        let empty = groups.is_empty();
        let rows: Vec<Div> = groups
            .iter()
            .map(|g| {
                let label = if searching { search_label(g) } else { g.label.clone() };
                let with_names = matches!(g.section, Section::Trait | Section::Augment);
                let tiles: Vec<Stateful<Div>> = g.facets.iter().map(|f| self.facet_tile(snapshot, f, with_names, cx)).collect();
                h_flex()
                    .items_start()
                    .gap(px(10.))
                    .child(div().flex_none().w(px(GROUP_LABEL_W)).pt(px(8.)).text_size(px(text_size::caption())).text_color(tk.text_secondary).child(label))
                    .child(h_flex().flex_1().min_w_0().flex_wrap().gap(px(if with_names { 6. } else { 4. })).children(tiles))
            })
            .collect();
        let pending = self.details_pending(snapshot);
        let hint = if pending > 0 {
            format!("Đang tải chi tiết của {pending} đội: trang bị và lõi còn được bổ sung.")
        } else {
            "Đội phải có đủ mọi mục đã chọn. Mục mờ: không còn đội nào khớp.".to_string()
        };
        let no_match = if searching { "Không có tướng, tộc/hệ, trang bị hay lõi nào khớp." } else { "Chưa có dữ liệu." };
        v_flex()
            .gap(px(8.))
            .child(
                v_flex()
                    .id("qf-picker-body")
                    .max_h(px(max_h))
                    .gap(px(10.))
                    // Room for the lock badges and check marks that hang off the tiles.
                    .pt(px(6.))
                    .pr(px(crate::ui::ui_layout::SCROLL_GUTTER))
                    .overflow_y_scrollbar()
                    .children(rows)
                    .when(empty, |d| d.child(div().py(px(12.)).text_size(px(text_size::body())).text_color(tk.text_secondary).child(no_match))),
            )
            .child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(hint))
    }

    /// One choice: accent ring + check mark when picked, dimmed when no remaining comp has it.
    fn facet_tile(&self, snapshot: &MetaSnapshot, facet: &Facet, with_name: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        let kind = facet.kind;
        let icon = icon_kind(kind);
        let picked = kind.is_in(&self.quick, &facet.id);
        let dead = facet.comps == 0 && !picked;
        let target = facet.id.clone();
        let tile = h_flex()
            .id(SharedString::from(format!("qf-pick-{kind:?}-{}", facet.id)))
            .relative()
            .flex_none()
            .items_center()
            .rounded(px(radius::MD))
            .when(picked, |d| d.bg(tk.selected))
            .map(|d| match with_name {
                true => d
                    .h(px(30.))
                    .gap(px(6.))
                    .pl(px(4.))
                    .pr(px(8.))
                    .border_1()
                    .border_color(if picked { tk.accent_text } else { tk.border })
                    .text_size(px(text_size::caption()))
                    .child(game_icon(snapshot, icon, &facet.id, 22., cx))
                    .child(div().whitespace_nowrap().child(facet.name.clone()))
                    .child(div().text_color(tk.text_secondary).child(facet.comps.to_string())),
                false => d
                    .p(px(1.))
                    .border_2()
                    .border_color(if picked { tk.accent_text } else { transparent_black() })
                    .child(game_icon(snapshot, icon, &facet.id, if kind == EntityKind::Unit { UNIT_TILE } else { ITEM_TILE }, cx))
                    .when(picked, |d| d.child(check_mark(cx))),
            })
            .map(|d| match dead {
                true => d.opacity(0.28),
                false => d.cursor_pointer().hover(|s| s.bg(tk.hover)).on_click(cx.listener(move |this, _, _, cx| {
                    this.edit_quick_filter(cx, |f| if kind.is_in(f, &target) { kind.remove_from(f, &target) } else { kind.add_to(f, &target) })
                })),
            });
        with_card(tile, icon, &facet.id)
    }
}

/// Round check mark on the top-right corner of a picked icon tile.
fn check_mark(cx: &App) -> Div {
    let tk = tokens(cx);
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
        .child(button_icon("check", 10.))
}
