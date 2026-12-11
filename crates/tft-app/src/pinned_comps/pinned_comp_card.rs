//! One pinned comp inside the mini window: tier badge + title (opens the comp), stats line,
//! unit icons (cost-bordered, ★★★ marker), carry builds, priority components, levelling pill and
//! the "Mở" / "Bỏ ghim" buttons. Clicks are re-emitted as `PinnedCompsEvent`s for the lead to handle.

use super::{PinnedCompsEvent, PinnedCompsView};
use crate::comp_view_parts::{card, tier_badge, tier_color};
use crate::format_helpers::{avg_place, pct};
use crate::design_tokens::{radius, text_size, tokens};
use crate::game_icons::{IconKind, game_icon};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, ui_button};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::rc::Rc;
use tft_core::meta_snapshot::{MetaComp, MetaSnapshot};

const UNIT_ICON: f32 = 28.;
const ITEM_ICON: f32 = 20.;
const MAX_CARRIES: usize = 3;
const MAX_CARRY_ITEMS: usize = 3;
const MAX_COMPONENTS: usize = 6;

/// Stats for the compact card: "Hạng TB 4.21 · Top 4 55%", avg place coloured by the comp tier.
fn stats_row(comp: &MetaComp, cx: &App) -> Div {
    let tk = tokens(cx);
    h_flex()
        .gap(px(4.))
        .text_size(px(text_size::micro()))
        .text_color(tk.text_secondary)
        .child("Hạng TB")
        .child(div().font_weight(FontWeight::BOLD).text_color(tier_color(comp.tier)).child(avg_place(comp.stats.avg_place)))
        .child(format!("· Top 4 {}", pct(comp.stats.top4)))
}

/// Units cheapest first; a gold ★★★ line (kept for alignment) sits above 3★ units.
fn unit_row(snapshot: &MetaSnapshot, comp: &MetaComp, cx: &App) -> Div {
    let mut units: Vec<&String> = comp.units.iter().collect();
    units.sort_by_key(|u| (snapshot.unit_cost(u), snapshot.unit_name(u)));
    h_flex().flex_wrap().gap(px(3.)).children(units.into_iter().map(|unit| {
        let stars = if comp.three_star.contains(unit) { "★★★" } else { "" };
        v_flex()
            .flex_none()
            .items_center()
            .child(div().h(px(9.)).text_size(px(8.)).line_height(px(9.)).text_color(rgb(0xf5c542)).child(stars))
            .child(game_icon(snapshot, IconKind::Champion, unit, UNIT_ICON, cx))
    }))
}

/// "carry ← item item item" rows (max 3 carries, 3 items each).
fn carry_rows(snapshot: &MetaSnapshot, comp: &MetaComp, cx: &App) -> Vec<Div> {
    let tk = tokens(cx);
    comp.carries
        .iter()
        .take(MAX_CARRIES)
        .map(|carry| {
            h_flex()
                .gap(px(4.))
                .items_center()
                .child(game_icon(snapshot, IconKind::Champion, &carry.unit, ITEM_ICON + 4., cx))
                .child(div().flex_none().text_color(tk.text_secondary).child(crate::ui::ui_button::button_icon("arrow-left", 13.)))
                .children(carry.items.iter().take(MAX_CARRY_ITEMS).map(|i| game_icon(snapshot, IconKind::Item, i, ITEM_ICON, cx)))
        })
        .collect()
}

/// "Đồ ưu tiên" row: component icons with how many the comp wants (top 6).
fn priority_row(snapshot: &MetaSnapshot, comp: &MetaComp, cx: &App) -> Option<Div> {
    let tk = tokens(cx);
    let parts: Vec<(String, u32)> = snapshot.component_priority(comp).into_iter().take(MAX_COMPONENTS).collect();
    if parts.is_empty() {
        return None;
    }
    Some(
        h_flex()
            .gap(px(5.))
            .items_center()
            .child(div().text_size(px(text_size::micro())).text_color(tk.text_secondary).child("Đồ ưu tiên"))
            .children(parts.into_iter().map(|(id, n)| {
                h_flex()
                    .gap(px(1.))
                    .items_center()
                    .child(game_icon(snapshot, IconKind::Item, &id, ITEM_ICON, cx))
                    .child(div().text_size(px(text_size::micro())).font_weight(FontWeight::SEMIBOLD).child(format!("×{n}")))
            })),
    )
}

/// The full card for one pinned comp.
pub fn comp_card(snapshot: &Rc<MetaSnapshot>, comp: &MetaComp, cx: &mut Context<PinnedCompsView>) -> Stateful<Div> {
    let tk = tokens(cx);
    let (open_id, unpin_id, title_id) = (comp.id.clone(), comp.id.clone(), comp.id.clone());
    let title = h_flex()
        .id(SharedString::from(format!("pinned-title-{}", comp.id)))
        .gap(px(6.))
        .items_center()
        .cursor_pointer()
        .child(tier_badge(comp.tier, 18.))
        .child(div().min_w_0().flex_1().overflow_hidden().whitespace_nowrap().text_ellipsis().font_weight(FontWeight::BOLD).child(comp.title.clone()))
        .on_click(cx.listener(move |_, _, _, cx| cx.emit(PinnedCompsEvent::Open(title_id.clone()))));
    let buttons = h_flex()
        .gap(px(6.))
        .child(
            ui_button(SharedString::from(format!("pinned-open-{}", comp.id)), ButtonVariant::Secondary, ButtonSize::Sm, false, false, cx)
                .child(crate::ui::ui_button::button_icon("arrow-right", 13.)).child("Mở")
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(PinnedCompsEvent::Open(open_id.clone())))),
        )
        .child(
            ui_button(SharedString::from(format!("pinned-unpin-{}", comp.id)), ButtonVariant::Ghost, ButtonSize::Sm, false, false, cx)
                .child(crate::ui::ui_button::button_icon("pushpin", 13.)).child("Bỏ ghim")
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(PinnedCompsEvent::Unpin(unpin_id.clone())))),
        );
    card(SharedString::from(format!("pinned-card-{}", comp.id)), false, cx)
        .gap(px(6.))
        .p(px(8.))
        .child(title)
        .child(stats_row(comp, cx))
        .child(unit_row(snapshot, comp, cx))
        .children(carry_rows(snapshot, comp, cx))
        .children(priority_row(snapshot, comp, cx))
        .when_some(comp.levelling.clone().filter(|l| !l.trim().is_empty()), |d, text| {
            d.child(
                div()
                    .px(px(8.))
                    .py(px(2.))
                    .rounded(px(radius::MD))
                    .bg(tk.fill_secondary)
                    .text_size(px(text_size::micro()))
                    .text_color(tk.accent_text)
                    .child(text),
            )
        })
        .child(buttons)
}
