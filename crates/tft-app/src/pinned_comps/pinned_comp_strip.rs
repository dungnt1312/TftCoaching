//! The always-visible strip of the pinned window, like MetaTFT's: the pinned comp's final board
//! (cheapest first) as champion portraits with ★★★ above 3★ targets, carry items on the
//! portrait's bottom edge and the name under it. Drags from anywhere (⋮ marks it). Right:
//! "open in app", "hide" (unpinning is done in the app), then "copy Team Planner code" and the ˅/˄ expand toggle.

use super::{HOTKEY_LABEL, PinnedCompsEvent, PinnedCompsView};
use crate::comp_unit_cell::{UnitCellSize, comp_unit_cell};
use crate::design_tokens::{text_size, tokens};
use crate::screens::comps_screen::comps::tab_options::by_cost;
use crate::ui::ui_button::{ButtonSize, IconButtonVariant, ui_icon_button};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

const CELL: UnitCellSize = UnitCellSize { portrait: 36., item: 12., width: 42. };
const CELL_GAP: f32 = 1.;
const GRIP_W: f32 = 12.;
const BUTTON: f32 = 22.;
/// Two buttons side by side + the gaps around them.
const SIDE_W: f32 = 2. * BUTTON + 6.;

/// Strip width for a board of `units` champions on one line: grip, cells, buttons, window border and
/// some slack (cells are rounded to whole pixels, which adds up at a zoom like 85%).
pub(super) fn strip_width(units: usize) -> f32 {
    GRIP_W + units as f32 * (CELL.width + CELL_GAP) + SIDE_W + 2. + 6.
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
        .w(px(GRIP_W))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .text_color(tk.text_secondary)
        .child("⋮");
    let body = match &comp {
        Some((snapshot, comp)) => h_flex().flex_1().min_w_0().gap(px(CELL_GAP)).py(px(4.)).children(by_cost(snapshot, &comp.units).iter().map(|u| comp_unit_cell(snapshot, comp, u, "pinned", CELL, true, cx))),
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
        let open_id = comp.id.clone();
        top = top.child(icon("pinned-open", "external-link", format!("Mở \"{}\" trong app", comp.title), cx).on_click(cx.listener(move |view, _, _, cx| view.click(PinnedCompsEvent::Open(open_id.clone()), cx))));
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
        // The whole strip is the drag handle. The hand, not `cursor_grab`: Windows has no grab
        // cursor and GPUI shows the arrow for it.
        .cursor_pointer()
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
