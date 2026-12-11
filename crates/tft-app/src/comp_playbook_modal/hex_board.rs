//! The board as the game / MetaTFT shows it: a real pointy-top hexagon grid, each champion on its
//! most common hex. Used by the comp detail ("Bố Trí Đội Hình"; `linked` = clicking a
//! champion opens its page) and the playbook modal (hover cards).
//!
//! MetaTFT numbers cells from the BACK row (cells 1-7, where carries stand) to the FRONT row
//! (cells 22-28, tanks): in the sample, Thresh/K'Sante sit on cells 22-28 and Jhin on 1/7. So the
//! front row is drawn on top (towards the opponents) and cell 1 is the bottom-left hex. Geometry
//! and hex painting come from `hex_board_shape` (same board as "Xếp đội hình" / MetaTFT: front row
//! flush, every second row shifted half a hex). At least 4 rows are drawn (empty hexes included);
//! more when the data has them (`CompDetails::board_rows`).

use crate::app_navigation::NavTarget;
use crate::comp_view_parts::{cost_color, hover_card, link, link_with_tip, section_label, unit_chip};
use crate::design_tokens::{text_size, tokens};
use crate::format_helpers::pct;
use crate::game_icons::{IconKind};
use crate::hex_board_shape::{HEX_RATIO, board_height, board_width, hex_cell_shape, hex_origin, hex_outline, hex_unit_picture};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::HashMap;
use tft_core::comp_details::{BOARD_COLS, BoardPlacement, CompDetails};
use tft_core::meta_snapshot::{MetaComp, MetaSnapshot};

/// Hex width range; the real width is derived from the available width so that
/// 7.5 hexes (odd rows are shifted by half a hex) + gaps always fit.
const HEX_MIN: f32 = 34.;
const HEX_MAX: f32 = 64.;
const HEX_GAP: f32 = 3.;
/// Rows drawn even when the data has fewer (the real board is 4 rows).
const MIN_ROWS: u8 = 4;
/// Slack kept free on the right (scrollbar, estimate error).
const BOARD_SLACK: f32 = 8.;

/// Hex width for a container `inner_w` wide.
pub(crate) fn slot_width(inner_w: f32) -> f32 {
    ((inner_w - BOARD_SLACK - 7. * HEX_GAP) / 7.5).clamp(HEX_MIN, HEX_MAX).floor()
}

/// Hex grid + the units without position data. `linked` makes champions clickable links to their
/// page; otherwise they only show their hover card.
pub(crate) fn render_hex_board(snapshot: &MetaSnapshot, comp: &MetaComp, d: &CompDetails, inner_w: f32, linked: bool, cx: &App) -> Div {
    let tk = tokens(cx);
    let muted = |text: &'static str| div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(text);
    let (placed, unplaced) = d.board_layout(&comp.units);
    if placed.is_empty() {
        return v_flex().flex_none().child(muted("Chưa có dữ liệu vị trí cho đội hình này."));
    }
    let hex_w = slot_width(inner_w);
    let hex_h = hex_w * HEX_RATIO;
    let rows = d.board_rows().max(MIN_ROWS);
    let by_cell: HashMap<u8, &BoardPlacement> = placed.iter().map(|p| (p.cell, p)).collect();
    let board_w = board_width(hex_w, HEX_GAP);
    let board_h = board_height(rows as usize, hex_w, HEX_GAP);

    let cells = (0..rows).flat_map(|display_row| {
        let back_row = rows - 1 - display_row;
        let by_cell = &by_cell;
        (0..BOARD_COLS).map(move |col| {
            let cell = back_row * BOARD_COLS + col + 1;
            let (x, y) = hex_origin(display_row as usize, col as usize, hex_w, HEX_GAP);
            let slot = div().absolute().left(px(x)).top(px(y)).w(px(hex_w)).h(px(hex_h));
            match by_cell.get(&cell) {
                Some(p) => slot.child(unit_hex(snapshot, d, p, hex_w, hex_h, linked, cx)),
                None => slot.child(hex_cell_shape(tk.surface, tk.border_strong, 1.)),
            }
        })
    });

    v_flex()
        .flex_none()
        .gap(px(6.))
        .child(div().relative().flex_none().w(px(board_w)).h(px(board_h)).children(cells))
        .when(!unplaced.is_empty(), |v| {
            v.child(section_label("Chưa có dữ liệu vị trí", cx)).child(h_flex().flex_wrap().gap(px(6.)).children(unplaced.iter().map(|u| {
                let chip = unit_chip(snapshot, u, None, true, cx);
                if linked {
                    link(SharedString::from(format!("board-unplaced-ulink-{u}")), NavTarget::Unit(u.clone()), chip).into_any_element()
                } else {
                    hover_card(SharedString::from(format!("board-unplaced-{u}")), IconKind::Champion, u, chip).into_any_element()
                }
            })))
        })
}

/// Champion on its hex: portrait filling the hexagon, cost-coloured outline, name band at the
/// bottom; tooltip / card says how often it stands there.
fn unit_hex(snapshot: &MetaSnapshot, d: &CompDetails, p: &BoardPlacement, hex_w: f32, hex_h: f32, linked: bool, cx: &App) -> AnyElement {
    let name = snapshot.unit_name(&p.unit);
    let picture = hex_unit_picture(snapshot, &p.unit, hex_w, cx);
    let label = div()
        .absolute()
        .left_0()
        .right_0()
        .top(px(hex_h * 0.62))
        .h(px(hex_h * 0.16))
        .flex()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .whitespace_nowrap()
        .bg(hsla(0., 0., 0., 0.55))
        .text_size(px((hex_w * 0.17).clamp(8., 11.)))
        .text_color(rgb(0xffffff))
        .child(name.clone());
    let hex = div()
        .relative()
        .size_full()
        .child(picture)
        .child(label)
        .child(hex_outline(cost_color(snapshot.unit_cost(&p.unit)), 2.5));
    if linked {
        let cells = d.positions.get(&p.unit);
        let total: f64 = cells.map_or(0., |c| c.iter().map(|(_, n)| n).sum());
        let here: f64 = cells.and_then(|c| c.iter().find(|(cell, _)| *cell == p.cell)).map_or(0., |(_, n)| *n);
        let share = if total > 0. { here / total } else { 0. };
        link_with_tip(SharedString::from(format!("board-cell-{}", p.cell)), NavTarget::Unit(p.unit.clone()), hex, format!("{name}: {} số ván đứng ở ô này · Xem chi tiết", pct(share))).size_full().into_any_element()
    } else {
        hover_card(SharedString::from(format!("board-cell-{}", p.cell)), IconKind::Champion, &p.unit, hex).size_full().into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{HEX_GAP, HEX_MAX, HEX_MIN, slot_width};

    #[test]
    fn slot_width_fits_panel_and_stays_bounded() {
        assert_eq!(slot_width(2000.), HEX_MAX);
        assert_eq!(slot_width(100.), HEX_MIN);
        let inner = 360.;
        let w = slot_width(inner);
        // 7 hexes + gaps + the half-hex shift of odd rows fit inside the panel.
        assert!(crate::hex_board_shape::board_width(w, HEX_GAP) <= inner);
    }
}
