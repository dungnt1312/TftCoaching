//! The always-visible strip of the pinned window, like MetaTFT's: the pinned comp's final board
//! (cheapest first) as champion portraits with ★★★ above 3★ targets, carry items on the
//! portrait's bottom edge and the name under it. Drags from anywhere (⋮ marks it). Right:
//! "open in app", "unpin", "hide", then "copy Team Planner code" and the ˅/˄ expand toggle.

use super::{HOTKEY_LABEL, PinnedCompsEvent, PinnedCompsView};
use crate::comp_view_parts::hover_card;
use crate::design_tokens::{text_size, tokens};
use crate::game_icons::{IconKind, game_icon, game_icon_card};
use crate::screens::comps_screen::comps::tab_options::by_cost;
use crate::ui::ui_button::{ButtonSize, IconButtonVariant, ui_icon_button};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::meta_snapshot::{MetaComp, MetaSnapshot};

const PORTRAIT: f32 = 36.;
const ITEM: f32 = 13.;
const CELL_W: f32 = 44.;
const BUTTON: f32 = 20.;

/// One champion: stars line, portrait (hover card), carry items overlapping its bottom, name.
fn unit_cell(snapshot: &MetaSnapshot, comp: &MetaComp, unit: &str, cx: &App) -> Div {
    let tk = tokens(cx);
    let items: Vec<&String> = comp.carries.iter().find(|c| c.unit == unit).map(|c| c.items.iter().take(3).collect()).unwrap_or_default();
    let stars = if comp.three_star.iter().any(|u| u == unit) { "★★★" } else { "" };
    v_flex()
        .flex_none()
        .w(px(CELL_W))
        .items_center()
        .child(div().h(px(10.)).text_size(px(9.)).line_height(px(10.)).text_color(rgb(0xf5c542)).child(stars))
        .child(hover_card(format!("pinned-unit-{unit}"), IconKind::Champion, unit, game_icon(snapshot, IconKind::Champion, unit, PORTRAIT, cx)))
        .child(h_flex().h(px(ITEM)).mt(px(-(ITEM / 2.))).gap(px(1.)).children(items.iter().enumerate().map(|(k, item)| game_icon_card(snapshot, IconKind::Item, item, ITEM, &format!("pinned-{unit}-{k}"), cx))))
        .child(div().w_full().overflow_hidden().whitespace_nowrap().text_ellipsis().text_center().text_size(px(10.)).line_height(px(12.)).child(snapshot.unit_name(unit)))
        .text_color(tk.text)
}

fn icon(id: &str, name: &'static str, tip: String, cx: &App) -> Stateful<Div> {
    ui_icon_button(SharedString::from(id.to_string()), name, IconButtonVariant::Ghost, ButtonSize::Sm, false, false, cx)
        .size(px(BUTTON))
        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
}

pub(super) fn strip(view: &PinnedCompsView, cx: &mut Context<PinnedCompsView>) -> Stateful<Div> {
    let tk = tokens(cx);
    let comp = view.snapshot.as_ref().and_then(|s| view.pinned.first().and_then(|id| s.comps.iter().find(|c| &c.id == id)).map(|c| (s.clone(), c.clone())));
    // Visual hint only: the whole strip drags (`window_drag_mover`), its buttons still click.
    let grip = div()
        .flex_none()
        .w(px(14.))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .cursor_grab()
        .text_color(tk.text_secondary)
        .child("⋮");
    let body = match &comp {
        Some((snapshot, comp)) => h_flex().flex_1().min_w_0().flex_wrap().gap(px(2.)).py(px(4.)).children(by_cost(snapshot, &comp.units).iter().map(|u| unit_cell(snapshot, comp, u, cx))),
        None => h_flex()
            .flex_1()
            .min_w_0()
            .py(px(10.))
            .text_size(px(text_size::caption()))
            .text_color(tk.text_secondary)
            .child("Chưa ghim đội hình. Bấm \"Ghim\" ở trang Đội hình."),
    };
    let mut top = h_flex().gap(px(1.));
    if let Some((_, comp)) = &comp {
        let (open_id, unpin_id) = (comp.id.clone(), comp.id.clone());
        top = top
            .child(icon("pinned-open", "external-link", format!("Mở \"{}\" trong app", comp.title), cx).on_click(cx.listener(move |view, _, _, cx| view.click(PinnedCompsEvent::Open(open_id.clone()), cx))))
            .child(icon("pinned-unpin", "pushpin", "Bỏ ghim".into(), cx).on_click(cx.listener(move |view, _, _, cx| view.click(PinnedCompsEvent::Unpin(unpin_id.clone()), cx))));
    }
    top = top.child(icon("pinned-close", "close", format!("Ẩn ({HOTKEY_LABEL})"), cx).on_click(cx.listener(|view, _, _, cx| view.click(PinnedCompsEvent::Close, cx))));
    let (chevron, tip) = if view.collapsed { ("chevron-down", "Mở rộng: lên cấp, trang bị, tộc/hệ, số liệu") } else { ("chevron-up", "Thu gọn") };
    let toggle = comp.is_some().then(|| icon("pinned-toggle", chevron, tip.into(), cx).on_click(cx.listener(|view, _, _, cx| if !view.drag.take_dragged() { view.toggle_collapsed(cx) })));
    // "Chép mã Team Planner" sits left of the toggle, in the room the wider top row leaves free.
    let planner = comp.as_ref().map(|(snapshot, comp)| {
        let code = tft_core::riot_team_planner_code::code_for_units(snapshot, &comp.units);
        crate::riot_planner_code_copy::planner_code_icon_button("pinned", code, ButtonSize::Sm, cx).size(px(BUTTON))
    });
    let side = v_flex()
        .flex_none()
        .h_full()
        .justify_between()
        .items_end()
        .py(px(3.))
        .pr(px(3.))
        .child(top)
        .child(h_flex().gap(px(1.)).children(planner).children(toggle));
    h_flex()
        .id("pinned-strip")
        .flex_none()
        .items_stretch()
        .when(!view.collapsed, |d| d.border_b_1().border_color(tk.border))
        // Drag from anywhere on the strip; the new position is saved when the button is released.
        .on_mouse_down(MouseButton::Left, cx.listener(|view, _, window, cx| {
            let this = cx.entity().downgrade();
            crate::window_drag_mover::start_drag(window, &view.drag, cx, move |moved, cx| {
                if moved {
                    this.update(cx, |_, cx| cx.emit(PinnedCompsEvent::Moved)).ok();
                }
            });
        }))
        .child(grip)
        .child(body)
        .child(side)
}
