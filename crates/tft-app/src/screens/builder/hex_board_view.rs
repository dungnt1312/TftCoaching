//! The 4×7 hex board of the team builder, odd rows shifted half a hex like the game. An occupied
//! hex shows the champion portrait filling the hexagon (cost-coloured edge), its name, stars on
//! top and items along the bottom edge. Hexes take dropped champions (pool, or another hex: move /
//! swap) and dropped items; an occupied hex can be dragged, clicked (select, then next star level)
//! and right-clicked (remove); an item icon is clicked off.

use super::builder_drag_payloads::{DragItem, DragPreview, DragUnit};
use crate::hex_board_shape::{HEX_RATIO, board_height, board_width, hex_cell_shape, hex_origin, hex_outline, hex_unit_picture};
use crate::comp_view_parts::cost_color;
use crate::design_tokens::{text_size, tokens};
use crate::game_icons::{IconKind, game_icon};
use crate::screens::builder_screen::BuilderScreen;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::team_planner_board::{BOARD_COLS, BOARD_ROWS, PlacedUnit};

const GAP: f32 = 5.;
const STAR_GOLD: u32 = 0xf5c542;
const HEX_MIN: f32 = 46.;
const HEX_MAX: f32 = 100.;
/// Board width per unit of hex width: 7 hexes + the half-hex shift of odd rows.
const BOARD_SPAN: f32 = 7.5;

/// Hex width filling `board_w` (the space left for the board).
pub(crate) fn hex_width_for(board_w: f32) -> f32 {
    ((board_w - BOARD_SPAN * GAP) / BOARD_SPAN).clamp(HEX_MIN, HEX_MAX).floor()
}

/// Board width for a hex width (to decide whether side panels fit beside it).
pub(crate) fn board_width_at(hex_w: f32) -> f32 {
    board_width(hex_w, GAP)
}

/// Board height for a hex width.
pub(crate) fn board_height_at(hex_w: f32) -> f32 {
    board_height(BOARD_ROWS, hex_w, GAP)
}

impl BuilderScreen {
    fn drop_unit(&mut self, cell: usize, drag: &DragUnit, cx: &mut Context<Self>) {
        match drag.from {
            Some(from) => self.state.current.move_unit(from, cell),
            None => self.state.current.place(&drag.unit, cell),
        }
        self.selected = Some(cell);
        self.board_changed(cx);
    }

    /// Portrait + name band + frame + stars + items of an occupied hex.
    fn unit_on_hex(&self, s: &MetaSnapshot, cell: usize, p: &PlacedUnit, hex_w: f32, frame: (Hsla, f32), cx: &mut Context<Self>) -> Vec<AnyElement> {
        let tk = tokens(cx);
        let hex_h = hex_w * HEX_RATIO;
        let item_px = (hex_w * 0.22).round();
        let picture = hex_unit_picture(s, &p.unit, hex_w, cx);
        let name = div()
            .absolute()
            .left_0()
            .right_0()
            .top(px(hex_h * 0.6))
            .h(px(hex_h * 0.15))
            .flex()
            .items_center()
            .justify_center()
            .bg(hsla(0., 0., 0., 0.55))
            .text_size(px((hex_w * 0.14).clamp(9., text_size::caption())))
            .text_color(rgb(0xffffff))
            .overflow_hidden()
            .whitespace_nowrap()
            .child(s.unit_name(&p.unit));
        let stars = div()
            .absolute()
            .left_0()
            .right_0()
            .top(px(hex_h * 0.03))
            .flex()
            .justify_center()
            .text_size(px((hex_w * 0.16).clamp(10., 15.)))
            .line_height(px((hex_w * 0.16).clamp(10., 15.)))
            .text_color(rgb(STAR_GOLD))
            .child("★".repeat(p.star as usize));
        let items = p.items.iter().enumerate().map(|(i, item)| {
            let tip = format!("{} · bấm để gỡ", s.item_name(item));
            div()
                .id(SharedString::from(format!("hex-{cell}-item-{i}")))
                .cursor_pointer()
                .rounded(px(3.))
                .border_1()
                .border_color(tk.canvas)
                .child(game_icon(s, IconKind::Item, item, item_px, cx))
                .tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.state.current.remove_item(cell, i);
                    this.board_changed(cx);
                }))
        });
        // Just above the name band: inside the hex, never over the row below.
        let items_row = h_flex().absolute().left_0().right_0().top(px(hex_h * 0.6 - item_px - 1.)).justify_center().gap(px(1.)).children(items);
        vec![
            picture,
            name.into_any_element(),
            hex_outline(frame.0, frame.1).into_any_element(),
            stars.into_any_element(),
            items_row.into_any_element(),
        ]
    }

    fn hex_cell(&self, s: &MetaSnapshot, cell: usize, hex_w: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        let unit = self.board().cells[cell].clone();
        let selected = self.selected == Some(cell) && unit.is_some();
        let mut el = div()
            .id(("builder-hex", cell))
            .relative()
            .size_full()
            .drag_over::<DragUnit>(|style, _, _, _| style.opacity(0.6))
            .drag_over::<DragItem>(|style, _, _, _| style.opacity(0.6))
            .on_drop(cx.listener(move |this, drag: &DragUnit, _, cx| this.drop_unit(cell, drag, cx)))
            .on_drop(cx.listener(move |this, drag: &DragItem, _, cx| {
                if !this.state.current.add_item(cell, &drag.item) {
                    this.notice = Some("Ô này chưa có tướng, hoặc tướng đã đủ 3 trang bị.".into());
                }
                this.selected = Some(cell);
                this.board_changed(cx);
            }));
        match unit {
            None => el = el.child(hex_cell_shape(tk.surface, tk.border_strong, 1.)),
            Some(p) => {
                let frame = if selected { (tk.accent_text, 4.) } else { (cost_color(s.unit_cost(&p.unit)), 3.) };
                el = el
                    .cursor_grab()
                    .children(self.unit_on_hex(s, cell, &p, hex_w, frame, cx))
                    .on_drag(DragUnit { unit: p.unit.clone(), from: Some(cell) }, move |d, grab, _, cx| DragPreview::unit(d, hex_w, grab, cx))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        // First click selects (clicked items go here); clicking it again raises the stars.
                        if this.selected == Some(cell) {
                            this.state.current.cycle_star(cell);
                        }
                        this.selected = Some(cell);
                        this.board_changed(cx);
                    }))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, _, _, cx| {
                            this.state.current.remove(cell);
                            this.board_changed(cx);
                        }),
                    );
            }
        }
        el
    }

    pub(crate) fn render_hex_board(&self, s: &MetaSnapshot, hex_w: f32, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let hex_h = hex_w * HEX_RATIO;
        let cells = (0..BOARD_ROWS * BOARD_COLS).map(|cell| {
            let (x, y) = hex_origin(cell / BOARD_COLS, cell % BOARD_COLS, hex_w, GAP);
            div()
                .absolute()
                .left(px(x))
                .top(px(y))
                .w(px(hex_w))
                .h(px(hex_h))
                .child(self.hex_cell(s, cell, hex_w, cx))
        });
        v_flex()
            .flex_none()
            .w(px(board_width_at(hex_w)))
            .gap(px(6.))
            .child(div().relative().w(px(board_width_at(hex_w))).h(px(board_height_at(hex_w))).children(cells))
            .child(
                div()
                    // Wraps under the board instead of running over the side panels.
                    .text_center()
                    .text_size(px(text_size::micro()))
                    .text_color(tk.text_tertiary)
                    .child("Bấm: chọn tướng · bấm lại: đổi sao · kéo: đổi chỗ · chuột phải: bỏ · bấm vào đồ trên tướng: gỡ đồ"),
            )
    }
}
