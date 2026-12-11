//! One pinned comp inside the mini window, dense like MetaTFT's overlay: a head line (tier badge,
//! title → opens the comp, avg place · top 4, open / unpin icon buttons), unit icons (★★★ marker
//! over 3★ units), carry builds on one line, priority components and the levelling hint.
//! Clicks are re-emitted as `PinnedCompsEvent`s for the lead to handle.

use super::{PinnedCompsEvent, PinnedCompsView};
use crate::comp_view_parts::{card, tier_badge, tier_color};
use crate::format_helpers::{avg_place, pct};
use crate::design_tokens::{radius, text_size, tokens};
use crate::game_icons::{IconKind, game_icon};
use crate::ui::ui_button::{ButtonSize, IconButtonVariant, ui_icon_button};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::rc::Rc;
use tft_core::meta_snapshot::{MetaComp, MetaSnapshot};

const UNIT_ICON: f32 = 24.;
const CARRY_ICON: f32 = 20.;
const ITEM_ICON: f32 = 16.;
const BUTTON: f32 = 20.;
const MAX_CARRIES: usize = 3;
const MAX_CARRY_ITEMS: usize = 3;
const MAX_COMPONENTS: usize = 6;

/// "4.21 · 55%": avg place coloured by the comp tier, then top 4 rate.
fn stats(comp: &MetaComp, cx: &App) -> Div {
    let tk = tokens(cx);
    h_flex()
        .flex_none()
        .gap(px(3.))
        .text_size(px(text_size::micro()))
        .text_color(tk.text_secondary)
        .child(div().font_weight(FontWeight::BOLD).text_color(tier_color(comp.tier)).child(avg_place(comp.stats.avg_place)))
        .child(format!("· {}", pct(comp.stats.top4)))
}

/// Units cheapest first, one line for up to 10; a small gold ★★★ sits over 3★ units.
fn unit_row(snapshot: &MetaSnapshot, comp: &MetaComp, cx: &App) -> Div {
    let mut units: Vec<&String> = comp.units.iter().collect();
    units.sort_by_key(|u| (snapshot.unit_cost(u), snapshot.unit_name(u)));
    h_flex().flex_wrap().gap(px(2.)).children(units.into_iter().map(|unit| {
        div()
            .relative()
            .flex_none()
            .child(game_icon(snapshot, IconKind::Champion, unit, UNIT_ICON, cx))
            .when(comp.three_star.contains(unit), |d| {
                d.child(
                    div()
                        .absolute()
                        .top(px(-4.))
                        .left_0()
                        .right_0()
                        .flex()
                        .justify_center()
                        .text_size(px(8.))
                        .line_height(px(9.))
                        .text_color(rgb(0xf5c542))
                        .child("★★★"),
                )
            })
    }))
}

/// All carry builds on one wrapping line: "carry item item item".
fn carry_row(snapshot: &MetaSnapshot, comp: &MetaComp, cx: &App) -> Option<Div> {
    if comp.carries.is_empty() {
        return None;
    }
    Some(h_flex().flex_wrap().gap_x(px(8.)).gap_y(px(3.)).children(comp.carries.iter().take(MAX_CARRIES).map(|carry| {
        h_flex()
            .flex_none()
            .gap(px(1.))
            .items_center()
            .child(game_icon(snapshot, IconKind::Champion, &carry.unit, CARRY_ICON, cx).mr(px(2.)))
            .children(carry.items.iter().take(MAX_CARRY_ITEMS).map(|i| game_icon(snapshot, IconKind::Item, i, ITEM_ICON, cx)))
    })))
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
            .gap(px(4.))
            .items_center()
            .child(div().text_size(px(text_size::micro())).text_color(tk.text_secondary).child("Ưu tiên"))
            .children(parts.into_iter().map(|(id, n)| {
                h_flex()
                    .gap(px(1.))
                    .items_center()
                    .child(game_icon(snapshot, IconKind::Item, &id, ITEM_ICON, cx))
                    .child(div().text_size(px(10.)).font_weight(FontWeight::SEMIBOLD).child(format!("×{n}")))
            })),
    )
}

/// The compact card for one pinned comp.
pub fn comp_card(snapshot: &Rc<MetaSnapshot>, comp: &MetaComp, cx: &mut Context<PinnedCompsView>) -> Stateful<Div> {
    let tk = tokens(cx);
    let (open_id, unpin_id, title_id) = (comp.id.clone(), comp.id.clone(), comp.id.clone());
    let title = h_flex()
        .id(SharedString::from(format!("pinned-title-{}", comp.id)))
        .flex_1()
        .min_w_0()
        .gap(px(5.))
        .items_center()
        .cursor_pointer()
        .child(tier_badge(comp.tier, 16.))
        .child(div().min_w_0().flex_1().overflow_hidden().whitespace_nowrap().text_ellipsis().font_weight(FontWeight::BOLD).child(comp.title.clone()))
        .on_click(cx.listener(move |_, _, _, cx| cx.emit(PinnedCompsEvent::Open(title_id.clone()))));
    let open = ui_icon_button(SharedString::from(format!("pinned-open-{}", comp.id)), "external-link", IconButtonVariant::Ghost, ButtonSize::Sm, false, false, cx)
        .size(px(BUTTON))
        .tooltip(|window, cx| Tooltip::new("Mở trong app").build(window, cx))
        .on_click(cx.listener(move |_, _, _, cx| cx.emit(PinnedCompsEvent::Open(open_id.clone()))));
    let unpin = ui_icon_button(SharedString::from(format!("pinned-unpin-{}", comp.id)), "pushpin", IconButtonVariant::Ghost, ButtonSize::Sm, false, false, cx)
        .size(px(BUTTON))
        .tooltip(|window, cx| Tooltip::new("Bỏ ghim").build(window, cx))
        .on_click(cx.listener(move |_, _, _, cx| cx.emit(PinnedCompsEvent::Unpin(unpin_id.clone()))));
    card(SharedString::from(format!("pinned-card-{}", comp.id)), false, cx)
        .gap(px(5.))
        .p(px(6.))
        .rounded(px(radius::MD))
        .child(h_flex().gap(px(4.)).items_center().child(title).child(stats(comp, cx)).child(open).child(unpin))
        .child(unit_row(snapshot, comp, cx))
        .children(carry_row(snapshot, comp, cx))
        .children(priority_row(snapshot, comp, cx))
        .when_some(comp.levelling.clone().filter(|l| !l.trim().is_empty()), |d, text| {
            d.child(
                div()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(text_size::micro()))
                    .text_color(tk.accent_text)
                    .child(text),
            )
        })
}
