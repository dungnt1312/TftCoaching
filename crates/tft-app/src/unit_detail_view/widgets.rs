//! Small building blocks of the champion detail view: card frame, tier letter, signed numbers,
//! the positioning hex heat map and the item icon strip.

use crate::design_tokens::{grade_color, radius, text_size, tokens};
use crate::game_icons::{IconKind, game_icon_card};
use crate::hex_board_shape::{HEX_RATIO, board_height, board_width, hex_cell_shape, hex_origin};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::HashMap;
use tft_core::meta_snapshot::MetaSnapshot;

/// Hexes per board row and rows on the board (cells 1-7 = back row, 22-28 = front row).
const COLS: u8 = 7;
const ROWS: u8 = 4;
const HEX_GAP: f32 = 3.;

/// Framed panel like MetaTFT's dark cards.
pub(crate) fn card(cx: &App) -> Div {
    let tk = tokens(cx);
    v_flex().gap(px(8.)).p(px(12.)).rounded(px(radius::LG)).border_1().border_color(tk.border).bg(tk.surface)
}

pub(crate) fn card_title(text: impl Into<SharedString>, cx: &App) -> Div {
    div().text_size(px(text_size::headline())).font_weight(FontWeight::SEMIBOLD).text_color(tokens(cx).text).child(text.into())
}

pub(crate) fn muted(text: impl Into<SharedString>, cx: &App) -> Div {
    div().text_size(px(text_size::caption())).text_color(tokens(cx).text_secondary).child(text.into())
}

/// S / A / B / C / D square.
pub(crate) fn letter_badge(letter: char) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(px(24.))
        .h(px(22.))
        .rounded(px(radius::MD))
        .bg(grade_color(letter))
        .text_color(rgb(0x1a1a1a))
        .text_size(px(text_size::caption()))
        .font_weight(FontWeight::BOLD)
        .child(letter.to_string())
}

/// "+0.09" / "-0.15" (two decimals, always signed).
pub(crate) fn signed(v: f64) -> String {
    if v.abs() < 0.005 { "+0.00".to_string() } else { format!("{v:+.2}") }
}

/// Lower placement = better = green; higher = orange; near zero = plain text.
pub(crate) fn delta_color(v: f64, cx: &App) -> Hsla {
    let tk = tokens(cx);
    if v <= -0.03 {
        tk.success
    } else if v >= 0.03 {
        rgb(0xf0a030).into()
    } else {
        tk.text
    }
}

/// Fixed-width right-aligned number cell.
pub(crate) fn num_cell(w: f32, text: impl Into<SharedString>, color: Hsla) -> Div {
    h_flex().w(px(w)).flex_none().justify_end().whitespace_nowrap().text_size(px(text_size::body())).text_color(color).child(text.into())
}

/// Item icons (hover cards) side by side; `scope` keeps element ids unique per row.
pub(crate) fn item_strip(snapshot: &MetaSnapshot, items: &[String], size: f32, scope: &str, cx: &App) -> Div {
    h_flex()
        .flex_none()
        .gap(px(3.))
        .children(items.iter().enumerate().map(|(i, item)| game_icon_card(snapshot, IconKind::Item, item, size, &format!("{scope}-{i}"), cx)))
}

/// Where the champion stands, as a heat map over the board drawn like "Xếp đội hình" (pointy-top
/// hexes from `hex_board_shape`, front row on top). `cells` = (cell 1-28 counted from the back
/// row, boards); `size` = hex width; `with_pct` prints the share on the hot cells.
pub(crate) fn hex_heat_map(cells: &[(u8, u64)], size: f32, with_pct: bool, cx: &App) -> Div {
    let tk = tokens(cx);
    let gold: Hsla = rgb(0xe8c15a).into();
    let total: u64 = cells.iter().map(|c| c.1).sum::<u64>().max(1);
    let max = cells.iter().map(|c| c.1).max().unwrap_or(1).max(1) as f32;
    let by_cell: HashMap<u8, u64> = cells.iter().copied().collect();
    let hex_h = size * HEX_RATIO;
    let hexes = (0..ROWS).flat_map(|display_row| {
        let back_row = ROWS - 1 - display_row;
        let by_cell = &by_cell;
        (0..COLS).map(move |col| {
            let cell = back_row * COLS + col + 1;
            let boards = by_cell.get(&cell).copied().unwrap_or(0);
            let heat = boards as f32 / max;
            let share = boards as f64 / total as f64;
            let (x, y) = hex_origin(display_row as usize, col as usize, size, HEX_GAP);
            let (fill, stroke) = if boards > 0 { (gold.opacity(0.10 + 0.80 * heat), gold.opacity(0.6)) } else { (tk.fill_secondary, tk.border) };
            div()
                .absolute()
                .left(px(x))
                .top(px(y))
                .w(px(size))
                .h(px(hex_h))
                .flex()
                .items_center()
                .justify_center()
                .child(hex_cell_shape(fill, stroke, 1.))
                .when(with_pct && share >= 0.02, |d| {
                    d.child(
                        div()
                            .relative()
                            .text_size(px(text_size::micro() - 1.))
                            .text_color(if heat > 0.55 { rgb(0x1a1a1a).into() } else { tk.text })
                            .child(format!("{:.0}%", share * 100.)),
                    )
                })
        })
    });
    div()
        .relative()
        .flex_none()
        .w(px(board_width(size, HEX_GAP)))
        .h(px(board_height(ROWS as usize, size, HEX_GAP)))
        .children(hexes.collect::<Vec<_>>())
}
#[cfg(test)]
mod tests {
    use super::signed;

    #[test]
    fn signed_numbers_always_carry_a_sign() {
        assert_eq!(signed(0.094), "+0.09");
        assert_eq!(signed(-0.153), "-0.15");
        assert_eq!(signed(0.001), "+0.00");
        assert_eq!(signed(-0.001), "+0.00");
    }
}
