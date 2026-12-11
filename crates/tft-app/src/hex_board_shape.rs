//! The board hex grid shared by every board view (Xếp đội hình, comp boards, champion position
//! heat map), with MetaTFT's geometry: pointy-top hexes, display row 0 = the FRONT row drawn on
//! top (towards the opponents) and not shifted, every odd display row shifted right by half a hex.
//!
//! GPUI cannot clip an image to a polygon, so champion portraits are pre-cut to the hexagon
//! (`tft_core::champion_hex_portrait`, transparent outside it) and `hex_unit_picture` draws them
//! under a `hex_outline`; nothing is painted outside the hex, so neighbours and any background
//! stay untouched.

use crate::design_tokens::tokens;
use crate::game_icons::{IconKind, game_icon, hex_portrait};
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;

/// Height of a pointy-top hex per unit of width (2 / √3).
pub const HEX_RATIO: f32 = 1.1547;
/// Hexes per row on the real board.
pub const BOARD_COLS: usize = 7;

/// Hexagon corners as fractions of the cell (top vertex first, clockwise).
const HEX: [(f32, f32); 6] = [(0.5, 0.), (1., 0.25), (1., 0.75), (0.5, 1.), (0., 0.75), (0., 0.25)];
/// Top-left corner of the hex at `display_row` (0 = front row, on top) and `col` (0 = left).
pub fn hex_origin(display_row: usize, col: usize, hex_w: f32, gap: f32) -> (f32, f32) {
    let shift = if display_row % 2 == 1 { (hex_w + gap) / 2. } else { 0. };
    let row_step = hex_w * HEX_RATIO * 0.75 + gap;
    (col as f32 * (hex_w + gap) + shift, display_row as f32 * row_step)
}

/// Width of a board of `BOARD_COLS` hexes per row (shifted rows included).
pub fn board_width(hex_w: f32, gap: f32) -> f32 {
    BOARD_COLS as f32 * (hex_w + gap) - gap + (hex_w + gap) / 2.
}

/// Height of a board of `rows` rows.
pub fn board_height(rows: usize, hex_w: f32, gap: f32) -> f32 {
    hex_origin(rows.max(1) - 1, 0, hex_w, gap).1 + hex_w * HEX_RATIO
}

fn polygon(bounds: Bounds<Pixels>, points: &[(f32, f32)], mut builder: PathBuilder) -> Option<Path> {
    let at = |(fx, fy): (f32, f32)| point(bounds.origin.x + bounds.size.width * fx, bounds.origin.y + bounds.size.height * fy);
    builder.move_to(at(points[0]));
    for p in &points[1..] {
        builder.line_to(at(*p));
    }
    builder.close();
    builder.build().ok()
}

/// A plain hex (empty cell, heat-map cell): `fill` inside, `stroke` outline. Fills its parent.
pub fn hex_cell_shape(fill: Hsla, stroke: Hsla, stroke_w: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            if let Some(p) = polygon(bounds, &HEX, PathBuilder::fill()) {
                window.paint_path(p, fill);
            }
            if let Some(p) = polygon(bounds, &HEX, PathBuilder::stroke(px(stroke_w))) {
                window.paint_path(p, stroke);
            }
        },
    )
    .absolute()
    .size_full()
}

/// Just the hex outline in `stroke`. Fills its parent; put it after the picture.
pub fn hex_outline(stroke: Hsla, stroke_w: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            if let Some(p) = polygon(bounds, &HEX, PathBuilder::stroke(px(stroke_w))) {
                window.paint_path(p, stroke);
            }
        },
    )
    .absolute()
    .size_full()
}

/// A champion's picture filling a hex cell of `hex_w`: the hexagon-cut portrait, or (until it is
/// built) a dark hex with the square icon centred.
pub fn hex_unit_picture(snapshot: &MetaSnapshot, unit: &str, hex_w: f32, cx: &App) -> AnyElement {
    match hex_portrait(snapshot, unit, cx) {
        Some(img) => div().absolute().inset_0().child(img).into_any_element(),
        None => div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(hex_cell_shape(tokens(cx).surface, tokens(cx).border_strong, 1.))
            .child(game_icon(snapshot, IconKind::Champion, unit, hex_w * 0.6, cx))
            .into_any_element(),
    }
}

#[cfg(test)]
mod tests {
    use super::{board_height, board_width, hex_origin};

    #[test]
    fn front_row_is_flush_and_odd_rows_shift_half_a_hex() {
        assert_eq!(hex_origin(0, 0, 40., 4.), (0., 0.));
        assert_eq!(hex_origin(1, 0, 40., 4.).0, 22.);
        assert_eq!(hex_origin(2, 0, 40., 4.).0, 0.);
        assert_eq!(hex_origin(0, 6, 40., 4.).0, 264.);
        // Last hex of a shifted row ends exactly at the board width.
        assert_eq!(hex_origin(1, 6, 40., 4.).0 + 40., board_width(40., 4.));
        assert!(board_height(4, 40., 4.) > 3. * 40.);
    }
}
