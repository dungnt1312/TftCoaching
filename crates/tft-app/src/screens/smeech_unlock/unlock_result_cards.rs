//! Right panel: summary line and one card per board. A card splits "Đã có" (pinned) from "Cần
//! thêm" (to buy), lists active and started traits, and opens the board in "Xếp đội hình".
//! Clicking a suggested champion pins it, so the list narrows around it.

use super::super::SmeechUnlockScreen;
use crate::comp_view_parts::unit_chip;
use crate::design_tokens::{radius, text_size, tokens};
use crate::entity_hover_card::with_card;
use crate::game_icons::{IconKind, game_icon};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, ui_button};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::trait_unlock_planner::{TraitUnlockGoal, UnlockBoard};

pub(super) fn render_results_panel(this: &SmeechUnlockScreen, s: &MetaSnapshot, goal: &TraitUnlockGoal, cx: &mut Context<SmeechUnlockScreen>) -> Div {
    let tk = tokens(cx);
    let summary = if this.searching && this.results.is_empty() {
        "Đang tìm đội hình...".to_string()
    } else if this.results.is_empty() {
        format!("Không có đội ≤ {} tướng đạt {} hệ với lựa chọn này — bỏ bớt tướng / bộ lọc.", goal.level, goal.traits_needed)
    } else if this.pinned.is_empty() {
        format!("{} đội đạt {} hệ · ít tướng nhất trước", this.results.len(), goal.traits_needed)
    } else {
        format!("{} đội quanh tướng đã chọn · ít tướng cần thêm nhất trước", this.results.len())
    };
    v_flex()
        .flex_1()
        .min_w_0()
        .h_full()
        .gap(px(8.))
        .child(
            h_flex()
                .flex_none()
                .items_center()
                .gap(px(8.))
                .child(div().text_size(px(text_size::headline())).font_weight(FontWeight::SEMIBOLD).text_color(if this.results.is_empty() { tk.text_secondary } else { tk.text }).child(summary))
                .when(this.searching && !this.results.is_empty(), |d| d.child(div().text_size(px(text_size::caption())).text_color(tk.text_tertiary).child("đang cập nhật..."))),
        )
        .child(
            div()
                .id("smeech-results-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scrollbar()
                .child(v_flex().gap(px(10.)).pr(px(crate::ui::ui_layout::SCROLL_GUTTER)).children(this.results.iter().enumerate().map(|(i, b)| render_card(this, s, goal, i, b, cx)).collect::<Vec<_>>())),
        )
}

fn pill(text: String, color: Hsla, bg: Hsla) -> Div {
    div().px(px(8.)).py(px(2.)).rounded_full().bg(bg).text_size(px(text_size::caption())).font_weight(FontWeight::SEMIBOLD).text_color(color).child(text)
}

fn trait_chip(s: &MetaSnapshot, scope: &str, trait_id: &str, label: String, active: bool, cx: &App) -> Stateful<Div> {
    let tk = tokens(cx);
    let chip = h_flex()
        .id(SharedString::from(format!("{scope}-{trait_id}")))
        .flex_none()
        .items_center()
        .gap(px(4.))
        .pl(px(2.))
        .pr(px(8.))
        .py(px(2.))
        .rounded_full()
        .text_size(px(text_size::caption()))
        .when(active, |d| d.bg(tk.fill_secondary).text_color(tk.text))
        .when(!active, |d| d.border_1().border_color(tk.border).text_color(tk.text_tertiary))
        .child(game_icon(s, IconKind::Trait, trait_id, 18., cx))
        .child(label);
    with_card(chip, IconKind::Trait, trait_id)
}

/// Champion chip; click toggles the pin (narrow the list around it / drop it).
fn unit_button(scope: &str, s: &MetaSnapshot, unit: &str, pinned: bool, cx: &mut Context<SmeechUnlockScreen>) -> Stateful<Div> {
    let tk = tokens(cx);
    let id = unit.to_string();
    let chip = div()
        .id(SharedString::from(format!("{scope}-u-{unit}")))
        .p(px(2.))
        .rounded(px(radius::MD))
        .cursor_pointer()
        .when(pinned, |d| d.bg(tk.selected))
        .hover(|d| d.bg(tk.hover))
        .child(unit_chip(s, unit, None, false, cx))
        .on_click(cx.listener(move |this, _, _, cx| this.toggle_pin(&id, cx)));
    with_card(chip, IconKind::Champion, unit)
}

fn group(label: &str, units: Vec<Stateful<Div>>, cx: &App) -> Div {
    v_flex()
        .flex_none()
        .gap(px(2.))
        .child(div().text_size(px(text_size::micro())).font_weight(FontWeight::SEMIBOLD).text_color(tokens(cx).text_secondary).child(label.to_string()))
        .child(h_flex().gap(px(2.)).children(units))
}

fn render_card(this: &SmeechUnlockScreen, s: &MetaSnapshot, goal: &TraitUnlockGoal, index: usize, board: &UnlockBoard, cx: &mut Context<SmeechUnlockScreen>) -> Stateful<Div> {
    let tk = tokens(cx);
    let scope = format!("smeech-board-{index}");
    let (have, add): (Vec<&String>, Vec<&String>) = board.units.iter().partition(|u| this.pinned.contains(u));
    let have: Vec<Stateful<Div>> = have.into_iter().map(|u| unit_button(&scope, s, u, true, cx)).collect();
    let add: Vec<Stateful<Div>> = add.into_iter().map(|u| unit_button(&scope, s, u, false, cx)).collect();
    let active: Vec<Stateful<Div>> = board.active.iter().map(|(t, c)| trait_chip(s, &scope, t, format!("{c} {}", s.trait_name(t)), true, cx)).collect();
    let near: Vec<Stateful<Div>> = board.near.iter().map(|(t, c, bp)| trait_chip(s, &scope, t, format!("{c}/{bp} {}", s.trait_name(t)), false, cx)).collect();
    let open = {
        let board = board.clone();
        ui_button(SharedString::from(format!("{scope}-open")), if index == 0 { ButtonVariant::Primary } else { ButtonVariant::Secondary }, ButtonSize::Sm, false, false, cx)
            .child(crate::ui::ui_button::button_icon("edit", 13.)).child("Mở trong Xếp đội hình")
            .on_click(cx.listener(move |this, _, _, cx| this.open_in_builder(&board, cx)))
    };
    let headline = if this.pinned.is_empty() { format!("{} tướng", board.units.len()) } else { format!("Cần thêm {} tướng", board.added) };
    let traits_ok = board.active.len() as u32 >= goal.traits_needed;
    v_flex()
        .id(SharedString::from(scope.clone()))
        .flex_none()
        .gap(px(8.))
        .p(px(12.))
        .rounded(px(radius::LG))
        .border_1()
        .border_color(if index == 0 { tk.accent_text } else { tk.border })
        .bg(tk.surface)
        .child(
            h_flex()
                .items_center()
                .gap(px(8.))
                .child(div().text_size(px(text_size::caption())).font_weight(FontWeight::BOLD).text_color(tk.text_tertiary).child(format!("#{}", index + 1)))
                .child(div().text_size(px(text_size::headline())).font_weight(FontWeight::BOLD).child(headline))
                .child(pill(format!("{}/{} hệ", board.active.len(), goal.traits_needed), if traits_ok { tk.success } else { tk.warning }, tk.fill_secondary))
                .child(pill(format!("{} vàng", board.total_cost), tk.text_secondary, tk.fill_secondary))
                .child(div().flex_1())
                .child(open),
        )
        .child(
            h_flex()
                .flex_wrap()
                .items_end()
                .gap(px(14.))
                .when(!have.is_empty(), |d| d.child(group("Đã có", have, cx)))
                .when(!add.is_empty(), |d| d.child(group(if this.pinned.is_empty() { "Tướng" } else { "Cần thêm" }, add, cx))),
        )
        .child(h_flex().flex_wrap().gap(px(6.)).children(active).children(near))
}
