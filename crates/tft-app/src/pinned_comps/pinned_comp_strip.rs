//! The always-visible strip of the pinned window, like MetaTFT's: the pinned comp's final board
//! (cheapest first) as champion portraits with ★★★ above 3★ targets, carry items on the
//! portrait's bottom edge and the name under it. Left: a ⋮ grip to drag the window. Right:
//! "open in app", "unpin", "hide" and the ˅/˄ expand toggle.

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

pub(super) fn strip(view: &PinnedCompsView, cx: &mut Context<PinnedCompsView>) -> Div {
    let tk = tokens(cx);
    let comp = view.snapshot.as_ref().and_then(|s| view.pinned.first().and_then(|id| s.comps.iter().find(|c| &c.id == id)).map(|c| (s.clone(), c.clone())));
    // Drag handle: the rest of the strip keeps its hover cards and clicks.
    let grip = div()
        .flex_none()
        .w(px(14.))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .cursor_grab()
        .text_color(tk.text_secondary)
        .window_control_area(WindowControlArea::Drag)
        .child("⋮");
    let body = match &comp {
        Some((snapshot, comp)) => h_flex().flex_1().min_w_0().flex_wrap().gap(px(2.)).py(px(4.)).children(by_cost(snapshot, &comp.units).iter().map(|u| unit_cell(snapshot, comp, u, cx))),
        None => h_flex()
            .flex_1()
            .min_w_0()
            .py(px(10.))
            .text_size(px(text_size::caption()))
            .text_color(tk.text_secondary)
            .window_control_area(WindowControlArea::Drag)
            .child("Chưa ghim đội hình. Bấm \"Ghim\" ở trang Đội hình."),
    };
    let mut top = h_flex().gap(px(1.));
    if let Some((_, comp)) = &comp {
        let (open_id, unpin_id) = (comp.id.clone(), comp.id.clone());
        top = top
            .child(icon("pinned-open", "external-link", format!("Mở \"{}\" trong app", comp.title), cx).on_click(cx.listener(move |_, _, _, cx| cx.emit(PinnedCompsEvent::Open(open_id.clone())))))
            .child(icon("pinned-unpin", "pushpin", "Bỏ ghim".into(), cx).on_click(cx.listener(move |_, _, _, cx| cx.emit(PinnedCompsEvent::Unpin(unpin_id.clone())))));
    }
    top = top.child(icon("pinned-close", "close", format!("Ẩn ({HOTKEY_LABEL})"), cx).on_click(cx.listener(|_, _, _, cx| cx.emit(PinnedCompsEvent::Close))));
    let (chevron, tip) = if view.collapsed { ("chevron-down", "Mở rộng: lên cấp, trang bị, tộc/hệ, số liệu") } else { ("chevron-up", "Thu gọn") };
    let toggle = comp.is_some().then(|| icon("pinned-toggle", chevron, tip.into(), cx).on_click(cx.listener(|view, _, _, cx| view.toggle_collapsed(cx))));
    let side = v_flex()
        .flex_none()
        .h_full()
        .justify_between()
        .items_end()
        .py(px(3.))
        .pr(px(3.))
        .child(top)
        .children(toggle);
    h_flex()
        .flex_none()
        .items_stretch()
        .when(!view.collapsed, |d| d.border_b_1().border_color(tk.border))
        .child(grip)
        .child(body)
        .child(side)
}
