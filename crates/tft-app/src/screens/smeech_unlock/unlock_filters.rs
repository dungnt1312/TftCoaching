//! Left panel: what is picked ("Đã chọn" strip with remove / import / clear), Tướng / Ấn tabs with
//! one search box, the cost / locked exclusions, and the scrolling champion or emblem grid.

use super::super::{PickTab, SmeechUnlockScreen};
use crate::comp_view_parts::{cost_color, search_box, section_label};
use crate::design_tokens::{radius, text_size, tokens};
use crate::entity_hover_card::with_card;
use crate::game_icons::{IconKind, game_icon};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, ui_button};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::meta_snapshot::{ItemKind, MetaSnapshot};
use tft_core::team_planner_board::emblem_trait;
use tft_core::text_search::SearchKey;
use tft_core::trait_unlock_planner::{TraitUnlockGoal, counts_toward_unlock};

/// Picker panel width (8 champions per row).
const PANEL_W: f32 = 476.;
const UNIT_PX: f32 = 34.;
const TILE_W: f32 = 46.;

pub(super) fn render_picker_panel(this: &SmeechUnlockScreen, s: &MetaSnapshot, goal: &TraitUnlockGoal, cx: &mut Context<SmeechUnlockScreen>) -> Div {
    let tk = tokens(cx);
    let tab = |id: &'static str, label: &'static str, value: PickTab, cx: &mut Context<SmeechUnlockScreen>| {
        let variant = if this.tab == value { ButtonVariant::Selected } else { ButtonVariant::Secondary };
        ui_button(id, variant, ButtonSize::Sm, false, false, cx).child(label).on_click(cx.listener(move |this, _, _, cx| {
            this.tab = value;
            cx.notify();
        }))
    };
    let grid = match this.tab {
        PickTab::Units => units_grid(this, s, goal, cx),
        PickTab::Emblems => emblem_grid(this, s, cx),
    };
    v_flex()
        .w(px(PANEL_W))
        .flex_none()
        .h_full()
        .gap(px(10.))
        .p(px(12.))
        .rounded(px(radius::LG))
        .border_1()
        .border_color(tk.border)
        .bg(tk.surface)
        .child(selected_section(this, s, goal, cx))
        .child(
            h_flex()
                .flex_none()
                .gap(px(6.))
                .items_center()
                .child(tab("smeech-tab-units", "Tướng", PickTab::Units, cx))
                .child(tab("smeech-tab-emblems", "Ấn", PickTab::Emblems, cx))
                .child(div().flex_1().child(search_box(&this.search, None, cx))),
        )
        .when(this.tab == PickTab::Units, |d| d.child(exclusion_row(this, cx)))
        .child(div().id("smeech-pick-scroll").flex_1().min_h_0().overflow_y_scrollbar().pr(px(crate::ui::ui_layout::SCROLL_GUTTER)).child(grid))
}

/// "Đã chọn": pinned champions and emblems (click ✕ to drop), import from the builder, clear.
fn selected_section(this: &SmeechUnlockScreen, s: &MetaSnapshot, goal: &TraitUnlockGoal, cx: &mut Context<SmeechUnlockScreen>) -> Div {
    let tk = tokens(cx);
    let chip = |id: String, icon: Div, name: String, cx: &App| {
        h_flex()
            .id(SharedString::from(id))
            .flex_none()
            .items_center()
            .gap(px(5.))
            .pl(px(2.))
            .pr(px(8.))
            .py(px(2.))
            .rounded_full()
            .bg(tokens(cx).fb_blue.opacity(0.18))
            .border_1()
            .border_color(tokens(cx).fb_blue)
            .cursor_pointer()
            .hover(|d| d.bg(tokens(cx).fb_blue.opacity(0.3)))
            .text_size(px(text_size::caption()))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(tokens(cx).text)
            .child(icon)
            .child(name)
            .child(div().text_color(tokens(cx).accent_text).child(crate::ui::ui_button::button_icon("close", 12.)))
    };
    let units = this.pinned.iter().map(|u| {
        let unit = u.clone();
        chip(format!("smeech-pinned-{u}"), game_icon(s, IconKind::Champion, u, 24., cx), s.unit_name(u), cx)
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_pin(&unit, cx)))
    });
    let emblems = this.emblems.iter().enumerate().map(|(i, e)| {
        let item = e.clone();
        chip(format!("smeech-held-emblem-{i}"), game_icon(s, IconKind::Item, e, 24., cx), s.item_name(e), cx)
            .on_click(cx.listener(move |this, _, _, cx| this.remove_emblem(&item, cx)))
    });
    let empty = this.pinned.is_empty() && this.emblems.is_empty();
    v_flex()
        .flex_none()
        .gap(px(8.))
        .child(
            h_flex()
                .items_center()
                .gap(px(6.))
                .child(section_label(format!("Đã chọn {}/{} tướng · {} ấn", this.pinned.len(), goal.level, this.emblems.len()), cx))
                .child(div().flex_1())
                .child(
                    ui_button("smeech-import", ButtonVariant::Ghost, ButtonSize::Sm, false, false, cx)
                        .child(crate::ui::ui_button::button_icon("import", 13.)).child("Lấy từ Xếp đội hình")
                        .on_click(cx.listener(|this, _, _, cx| this.import_from_builder(cx))),
                )
                .when(!empty, |d| d.child(ui_button("smeech-clear", ButtonVariant::Ghost, ButtonSize::Sm, false, false, cx).child(crate::ui::ui_button::button_icon("trash", 13.)).child("Xóa hết").on_click(cx.listener(|this, _, _, cx| this.clear_picks(cx))))),
        )
        .child(if empty {
            div()
                .text_size(px(text_size::caption()))
                .text_color(tk.text_tertiary)
                .child("Chưa chọn gì — bấm tướng bạn đang có (và ấn đang cầm) bên dưới. Chưa chọn thì app gợi ý đội ít tướng nhất.")
        } else {
            h_flex().flex_wrap().gap(px(6.)).children(units.collect::<Vec<_>>()).children(emblems.collect::<Vec<_>>())
        })
        .when_some(this.notice.clone(), |d, n| d.child(div().text_size(px(text_size::caption())).text_color(tk.warning).child(n)))
}

fn exclusion_row(this: &SmeechUnlockScreen, cx: &mut Context<SmeechUnlockScreen>) -> Div {
    let toggle = |id: &'static str, label: &'static str, on: bool, flip: fn(&mut SmeechUnlockScreen), cx: &mut Context<SmeechUnlockScreen>| {
        let variant = if on { ButtonVariant::Selected } else { ButtonVariant::Secondary };
        ui_button(id, variant, ButtonSize::Sm, false, false, cx).when(on, |b| b.child(crate::ui::ui_button::button_icon("check", 13.))).child(label.to_string()).on_click(cx.listener(move |this, _, _, cx| {
            flip(this);
            this.search(cx);
        }))
    };
    h_flex()
        .flex_none()
        .flex_wrap()
        .gap(px(6.))
        .child(toggle("smeech-ex4", "Bỏ 4 vàng", this.exclude_4, |t| t.exclude_4 = !t.exclude_4, cx))
        .child(toggle("smeech-ex5", "Bỏ 5 vàng", this.exclude_5, |t| t.exclude_5 = !t.exclude_5, cx))
        .child(toggle("smeech-exlock", "Bỏ tướng cần mở khóa", this.exclude_locked, |t| t.exclude_locked = !t.exclude_locked, cx))
}

fn unit_tile(this: &SmeechUnlockScreen, s: &MetaSnapshot, id: &str, locked: bool, cx: &mut Context<SmeechUnlockScreen>) -> Stateful<Div> {
    let tk = tokens(cx);
    let pinned = this.pinned.iter().any(|u| u == id);
    // Once something is picked, the rest steps back a little so the picks stand out.
    let dimmed = !pinned && (!this.pinned.is_empty() || (locked && this.exclude_locked));
    let dim_to = if locked && this.exclude_locked { 0.35 } else { 0.6 };
    let unit = id.to_string();
    let tile = v_flex()
        .id(SharedString::from(format!("smeech-unit-{id}")))
        .relative()
        .w(px(TILE_W))
        .items_center()
        .gap(px(1.))
        .p(px(2.))
        .rounded(px(radius::MD))
        .cursor_pointer()
        .border_2()
        .border_color(if pinned { tk.fb_blue } else { transparent_black() })
        .when(pinned, |d| d.bg(tk.fb_blue.opacity(0.2)))
        .when(dimmed, |d| d.opacity(dim_to))
        .hover(|d| d.bg(tk.hover).opacity(1.))
        .child(game_icon(s, IconKind::Champion, id, UNIT_PX, cx))
        .child(
            div()
                .w_full()
                .text_center()
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .text_size(px(text_size::micro()))
                .when(pinned, |d| d.font_weight(FontWeight::BOLD).text_color(tk.accent_text))
                .when(!pinned, |d| d.text_color(tk.text))
                .child(s.unit_name(id)),
        )
        .when(pinned, |d| d.child(check_badge(cx)))
        .on_click(cx.listener(move |this, _, _, cx| this.toggle_pin(&unit, cx)));
    with_card(tile, IconKind::Champion, id)
}

/// Accent ✓ disc in the top-right corner of a picked champion.
pub(super) fn check_badge(cx: &App) -> Div {
    let tk = tokens(cx);
    div()
        .absolute()
        .top(px(-5.))
        .right(px(-5.))
        .size(px(16.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(tk.fb_blue)
        .border_1()
        .border_color(tk.surface)
        .text_color(tk.white)
        .child(crate::ui::ui_button::button_icon("check", 11.))
}

fn units_grid(this: &SmeechUnlockScreen, s: &MetaSnapshot, goal: &TraitUnlockGoal, cx: &mut Context<SmeechUnlockScreen>) -> Div {
    let tk = tokens(cx);
    let goal_name = s.unit_name(&goal.unit);
    let pool: Vec<(&str, u8, bool)> = s
        .champion_pool()
        .into_iter()
        .filter(|(_, u)| u.cost <= 5 && u.name != goal_name)
        .filter(|(_, u)| {
            let traits: Vec<String> = u.traits.iter().map(|t| s.trait_name(t)).collect();
            SearchKey::new(std::iter::once(u.name.as_str()).chain(traits.iter().map(String::as_str))).matches(&this.query)
        })
        .map(|(id, u)| (id, u.cost, u.unlock.is_some()))
        .collect();
    if pool.is_empty() {
        return div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child("Không có tướng nào khớp.");
    }
    let mut costs: Vec<u8> = pool.iter().map(|p| p.1).collect();
    costs.dedup();
    let rows = costs.into_iter().map(|cost| {
        let tiles: Vec<Stateful<Div>> = pool.iter().filter(|p| p.1 == cost).map(|(id, _, locked)| unit_tile(this, s, id, *locked, cx)).collect();
        h_flex()
            .items_start()
            .gap(px(6.))
            .child(
                div()
                    .flex_none()
                    .w(px(30.))
                    .mt(px(10.))
                    .py(px(1.))
                    .rounded(px(radius::MD))
                    .bg(cost_color(cost).opacity(0.16))
                    .text_center()
                    .text_size(px(text_size::body()))
                    .font_weight(FontWeight::BOLD)
                    .text_color(cost_color(cost))
                    .child(format!("{cost}$")),
            )
            .child(h_flex().flex_1().flex_wrap().gap(px(3.)).pt(px(5.)).children(tiles))
    });
    v_flex()
        .gap(px(8.))
        .children(rows.collect::<Vec<_>>())
        .child(div().text_size(px(text_size::micro())).text_color(tk.text_tertiary).child("Ổ khóa trên ảnh = tướng phải mở khóa trước mới lên shop."))
}

/// Emblems of traits that count toward the unlock, with names; click adds one.
fn emblem_grid(this: &SmeechUnlockScreen, s: &MetaSnapshot, cx: &mut Context<SmeechUnlockScreen>) -> Div {
    let tk = tokens(cx);
    let tiles: Vec<Stateful<Div>> = s
        .items_of_kind(ItemKind::Emblem)
        .into_iter()
        .filter(|id| emblem_trait(s, id).and_then(|t| s.traits.get(&t)).is_some_and(counts_toward_unlock))
        .filter(|id| SearchKey::new([s.item_name(id).as_str()]).matches(&this.query))
        .map(|id| {
            let item = id.to_string();
            let held = this.emblems.iter().filter(|e| *e == id).count();
            let tile = h_flex()
                .id(SharedString::from(format!("smeech-emblem-{id}")))
                .w(px(214.))
                .items_center()
                .gap(px(6.))
                .p(px(4.))
                .rounded(px(radius::MD))
                .cursor_pointer()
                .border_1()
                .border_color(if held > 0 { tk.fb_blue } else { transparent_black() })
                .when(held > 0, |d| d.bg(tk.fb_blue.opacity(0.18)))
                .hover(|d| d.bg(tk.hover))
                .child(game_icon(s, IconKind::Item, id, 26., cx))
                .child(div().flex_1().overflow_hidden().text_ellipsis().whitespace_nowrap().text_size(px(text_size::caption())).child(s.item_name(id)))
                .when(held > 0, |d| d.child(div().text_size(px(text_size::caption())).font_weight(FontWeight::BOLD).text_color(tk.accent_text).child(format!("×{held}"))))
                .on_click(cx.listener(move |this, _, _, cx| this.add_emblem(&item, cx)));
            with_card(tile, IconKind::Item, id)
        })
        .collect();
    v_flex()
        .gap(px(6.))
        .child(div().text_size(px(text_size::micro())).text_color(tk.text_tertiary).child("Bấm để thêm 1 ấn (bấm nhiều lần nếu có nhiều). Mỗi ấn cộng 1 vào hệ của nó."))
        .child(h_flex().flex_wrap().gap(px(4.)).children(tiles))
}
