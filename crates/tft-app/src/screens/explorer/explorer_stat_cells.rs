//! Number columns shared by the Explorer tables: column widths, the green → yellow → red scale of
//! placements and the "Tần suất" cell (games over a share bar), like MetaTFT's tables.

use crate::design_tokens::{text_size, tokens};
use crate::format_helpers::{fmt_count, pct1, place_change};
use gpui_kit::component::v_flex;
use gpui_kit::*;

/// Width of a number column as a share of the table; the first column takes the rest.
pub const STAT_W: f32 = 0.105;
pub const FREQ_W: f32 = 0.13;

/// MetaTFT's scale: `t` -1 = best (green), 0 = average (yellow), 1 = worst (red).
fn heat(t: f64) -> Hsla {
    const GREEN: [f64; 3] = [191., 254., 127.];
    const YELLOW: [f64; 3] = [254., 223., 127.];
    const RED: [f64; 3] = [255., 97., 101.];
    let t = t.clamp(-1., 1.);
    let end = if t < 0. { GREEN } else { RED };
    let mix = |i: usize| ((YELLOW[i] + (end[i] - YELLOW[i]) * t.abs()) / 255.) as f32;
    Rgba { r: mix(0), g: mix(1), b: mix(2), a: 1. }.into()
}

/// Average placement: 3.5 or better = green, 4.5 = yellow, 5.5 or worse = red.
pub fn place_heat(avg: f64) -> Hsla {
    heat(avg - 4.5)
}

/// Placement change: ±0.5 = full colour.
pub fn change_heat(change: f64) -> Hsla {
    heat(change / 0.5)
}

/// Top 4 rate (50% = average).
pub fn top4_heat(rate: f64) -> Hsla {
    heat((0.5 - rate) / 0.15)
}

/// Win rate (12.5% = average).
pub fn win_heat(rate: f64) -> Hsla {
    heat((0.125 - rate) / 0.06)
}

/// One centred number.
pub fn stat_cell(text: String) -> Div {
    div().flex_none().w(relative(STAT_W)).text_center().child(text)
}

/// A signed placement change; "—" when there is nothing to compare with.
pub fn change_cell(change: Option<f64>, cx: &App) -> Div {
    match change {
        Some(c) => stat_cell(place_change(c)).text_color(change_heat(c)),
        None => stat_cell("—".into()).text_color(tokens(cx).text_secondary),
    }
}

/// Games over a bar filled to the row's share of the query's games.
pub fn frequency_cell(games: u64, share: f64, cx: &App) -> Div {
    let tk = tokens(cx);
    let share = share.clamp(0., 1.);
    v_flex().flex_none().w(relative(FREQ_W)).items_center().gap(px(2.)).child(fmt_count(games)).child(
        div()
            .relative()
            .w(relative(0.9))
            .h(px(13.))
            .bg(tk.fill_pressed)
            .child(div().absolute().left_0().top_0().h_full().w(relative(share as f32)).bg(rgb(0x3f8a43)))
            .child(div().absolute().inset_0().flex().items_center().justify_center().text_size(px(text_size::micro())).line_height(px(13.)).child(pct1(share))),
    )
}

#[cfg(test)]
mod tests {
    use super::{change_heat, place_heat};

    #[test]
    fn scale_runs_green_yellow_red_and_clamps() {
        assert_eq!(place_heat(3.0), place_heat(3.5));
        assert_eq!(place_heat(4.5), change_heat(0.));
        assert_eq!(place_heat(8.), change_heat(0.5));
        assert_ne!(place_heat(3.5), place_heat(4.5));
    }
}
