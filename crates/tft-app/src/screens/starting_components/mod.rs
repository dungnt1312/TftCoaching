//! Render parts of the "Đồ khởi đầu" page: component picker, held chips, "Ghép được" strip and
//! result cards. `StartingComponentsScreen` (in `starting_components_screen.rs`) owns the state.

use super::StartingComponentsScreen;
use crate::app_navigation::{NavTarget, navigate};
use crate::comp_view_parts::{card, link, section_label, tier_badge, unit_chip};
use crate::design_tokens::{radius, text_size, tokens};
use crate::format_helpers::{avg_place, pct};
use crate::game_icons::{IconKind, game_icon};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, ui_button};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use crate::screens::comps_screen::comps_link_button;
use tft_core::comp_quick_filter::CompQuickFilter;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::starting_components_finder::CompMatch;

pub const MAX_HELD: usize = 6;
const ICON_PX: f32 = 36.;

/// Row of every component icon; a click adds one copy (up to `MAX_HELD`).
pub fn picker(this: &StartingComponentsScreen, snapshot: &MetaSnapshot, cx: &mut Context<StartingComponentsScreen>) -> Div {
    let tk = tokens(cx);
    let full = this.held.len() >= MAX_HELD;
    let cells = this.components.iter().map(|id| {
        let name = SharedString::from(snapshot.item_name(id));
        let target = id.clone();
        div()
            .id(SharedString::from(format!("start-pick-{id}")))
            .flex_none()
            .p(px(3.))
            .rounded(px(radius::MD))
            .border_1()
            .border_color(tk.border)
            .when(full, |d| d.opacity(0.4))
            .when(!full, |d| d.cursor_pointer().hover(|s| s.bg(tk.fill_pressed)))
            .child(game_icon(snapshot, IconKind::Item, id, ICON_PX, cx))
            .tooltip(move |window, cx| Tooltip::new(name.clone()).build(window, cx))
            .on_click(cx.listener(move |this, _, _, cx| this.add_component(target.clone(), cx)))
    });
    h_flex().flex_wrap().gap(px(6.)).children(cells)
}

/// Held components as removable chips with counts, plus the "Xóa hết" button.
pub fn held_row(this: &StartingComponentsScreen, snapshot: &MetaSnapshot, cx: &mut Context<StartingComponentsScreen>) -> Div {
    let tk = tokens(cx);
    if this.held.is_empty() {
        return div().text_color(tk.text_secondary).child("Bấm các mảnh đồ bạn đang có để xem đội hình hợp nhất.");
    }
    let mut ids: Vec<&String> = Vec::new();
    for id in &this.held {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    let chips = ids.into_iter().map(|id| {
        let count = this.held.iter().filter(|h| *h == id).count();
        let target = id.clone();
        h_flex()
            .id(SharedString::from(format!("start-held-{id}")))
            .flex_none()
            .items_center()
            .gap(px(5.))
            .pl(px(3.))
            .pr(px(8.))
            .py(px(3.))
            .rounded(px(radius::MD))
            .bg(tk.fill_secondary)
            .cursor_pointer()
            .hover(|s| s.bg(tk.fill_pressed))
            .text_size(px(text_size::caption()))
            .child(game_icon(snapshot, IconKind::Item, id, 24., cx))
            .child(format!("{}{}", snapshot.item_name(id), if count > 1 { format!(" ×{count}") } else { String::new() }))
            .child(crate::ui::ui_button::button_icon("close", 11.))
            .tooltip(|window, cx| Tooltip::new("Bấm để bỏ một mảnh").build(window, cx))
            .on_click(cx.listener(move |this, _, _, cx| this.remove_component(&target, cx)))
    });
    h_flex().flex_wrap().items_center().gap(px(6.)).children(chips).child(
        ui_button("start-clear", ButtonVariant::Secondary, ButtonSize::Sm, false, false, cx)
            .child(crate::ui::ui_button::button_icon("trash", 13.)).child("Xóa hết")
            .on_click(cx.listener(|this, _, _, cx| this.clear(cx))),
    )
}

/// "Xem trong Đội hình": comps list filtered by the distinct held components (all must be used).
pub fn open_in_comps_button(this: &StartingComponentsScreen, cx: &App) -> Option<Stateful<Div>> {
    if this.held.is_empty() {
        return None;
    }
    let mut components: Vec<String> = Vec::new();
    for id in &this.held {
        if !components.contains(id) {
            components.push(id.clone());
        }
    }
    Some(comps_link_button("start-open-comps", "Xem trong Đội hình", CompQuickFilter { components, ..Default::default() }, cx))
}

/// "Ghép được" strip: items two held components craft, each linking to its item page.
pub fn craft_strip(this: &StartingComponentsScreen, snapshot: &MetaSnapshot, cx: &App) -> Div {
    let items = this.crafts.iter().map(|id| {
        link(
            SharedString::from(format!("start-craft-{id}")),
            NavTarget::Item(id.clone()),
            div().p(px(2.)).child(game_icon(snapshot, IconKind::Item, id, ICON_PX, cx)),
        )
    });
    v_flex().gap(px(6.)).child(section_label("Ghép được", cx)).child(h_flex().flex_wrap().gap(px(6.)).children(items))
}

/// One result card: tier, title, units, fit, craftable carry items, stats; click opens the comp.
pub fn result_card(snapshot: &MetaSnapshot, m: &CompMatch, cx: &App) -> Stateful<Div> {
    let tk = tokens(cx);
    let comp = &snapshot.comps[m.comp_index];
    let target = NavTarget::Comp(comp.id.clone());
    let used_names: Vec<String> = m.used.iter().map(|(id, n)| format!("{}{}", snapshot.item_name(id), if *n > 1 { format!(" ×{n}") } else { String::new() })).collect();
    let pairs = m.pairs.iter().map(|p| {
        h_flex()
            .flex_none()
            .items_center()
            .gap(px(5.))
            .text_size(px(text_size::caption()))
            .child(game_icon(snapshot, IconKind::Item, &p.item, 22., cx))
            .child(format!("{} → {}", snapshot.item_name(&p.item), snapshot.unit_name(&p.unit)))
            .child(game_icon(snapshot, IconKind::Champion, &p.unit, 22., cx))
    });
    card(SharedString::from(format!("start-comp-{}", comp.id)), false, cx)
        .cursor_pointer()
        .hover(|s| s.border_color(tk.accent_text))
        .on_click(move |_, _, cx| navigate(target.clone(), cx))
        .child(
            h_flex()
                .items_center()
                .gap(px(10.))
                .child(tier_badge(comp.tier, 26., cx))
                .child(div().min_w_0().flex_1().font_weight(FontWeight::SEMIBOLD).child(comp.title.clone()))
                .child(
                    div()
                        .flex_none()
                        .text_size(px(text_size::caption()))
                        .text_color(tk.text_secondary)
                        .child(format!("Hạng TB {} · Top 4 {}", avg_place(comp.stats.avg_place), pct(comp.stats.top4))),
                ),
        )
        .child(h_flex().flex_wrap().gap(px(4.)).children(comp.units.iter().map(|u| unit_chip(snapshot, u, None, false, cx))))
        .child(
            div()
                .text_size(px(text_size::caption()))
                .text_color(tk.text_secondary)
                .child(format!("Hợp: {}/{} mảnh{}", m.used_total, m.held_total, if used_names.is_empty() { String::new() } else { format!(" ({})", used_names.join(", ")) })),
        )
        .when(!m.pairs.is_empty(), |d| d.child(h_flex().flex_wrap().gap(px(12.)).children(pairs)))
}
