//! "20 Trận Gần Nhất" block of the player page (left half of the top card, MetaTFT layout): 2-row
//! medal strip and 1st..8th bar chart next to three stacked stat tiles, then the "Phong Cách
//! Chơi" sliders. The queue comes from the page's queue tabs.

use super::super::PlayerScreen;
use super::player_overview_cards::{placement_bars, placement_square};
use super::player_rank_format::avg_place_color;
use super::player_style_view::render_style_sliders;
use crate::design_tokens::{radius, text_size, tokens};
use crate::format_helpers::avg_place;
use crate::ui::ui_layout::section_title;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::player_profile::PlayerMatch;
use tft_core::player_style_tags::PlayerStyle;

const STRIP_SQUARE_PX: f32 = 24.;
const STRIP_GAP: f32 = 4.;
const STRIP_COLUMNS: usize = 10;
const BARS_H: f32 = 112.;
const TILES_W: f32 = 84.;
/// Width of the whole block: the strip (10 squares) + the tile column.
pub(crate) const RECENT_BLOCK_W: f32 = STRIP_COLUMNS as f32 * (STRIP_SQUARE_PX + STRIP_GAP) - STRIP_GAP + 14. + TILES_W;

impl PlayerScreen {
    /// `recent` = newest first, already filtered by the queue tabs and capped at 20.
    pub(crate) fn render_recent_matches(&self, recent: &[&PlayerMatch], style: &PlayerStyle, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let valid: Vec<&&PlayerMatch> = recent.iter().filter(|m| (1..=8).contains(&m.placement)).collect();
        let n = valid.len();
        let mut placements = [0u32; 8];
        for m in &valid {
            placements[m.placement as usize - 1] += 1;
        }
        let avg = if n == 0 { 0. } else { valid.iter().map(|m| m.placement as f64).sum::<f64>() / n as f64 };
        let rate = |count: usize| if n == 0 { "—".to_string() } else { format!("{:.0}%", count as f64 / n as f64 * 100.) };
        let tile = |label: &str, value: String, color: Option<Hsla>| {
            v_flex()
                .flex_1()
                .items_center()
                .justify_center()
                .gap(px(1.))
                .py(px(8.))
                .rounded(px(radius::MD))
                .bg(tk.fill_secondary)
                .child(div().text_size(px(text_size::headline() + 2.)).font_weight(FontWeight::BOLD).when_some(color, |d, c| d.text_color(c)).child(value))
                .child(div().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(label.to_string()))
        };
        // Newest match first, 10 per row.
        let rows = recent.chunks(STRIP_COLUMNS).map(|row| h_flex().gap(px(STRIP_GAP)).children(row.iter().map(|m| placement_square(m.placement, STRIP_SQUARE_PX, cx))));
        let tiles = v_flex()
            .flex_none()
            .w(px(TILES_W))
            .gap(px(6.))
            .child(tile("Hạng TB", if n == 0 { "—".into() } else { avg_place(avg) }, (n > 0).then(|| avg_place_color(avg))))
            .child(tile("Top 4", rate(valid.iter().filter(|m| m.placement <= 4).count()), None))
            .child(tile("Thắng", rate(valid.iter().filter(|m| m.placement == 1).count()), None));
        let left = v_flex().flex_1().min_w_0().gap(px(12.)).child(v_flex().gap(px(STRIP_GAP)).children(rows)).child(placement_bars(placements, BARS_H, cx));
        v_flex()
            .flex_none()
            .w(px(RECENT_BLOCK_W))
            .gap(px(10.))
            .child(section_title(format!("{} Trận Gần Nhất", recent.len()), None, cx))
            .child(h_flex().items_stretch().gap(px(14.)).child(left).child(tiles))
            .child(v_flex().gap(px(8.)).pt(px(4.)).child(section_title("Phong Cách Chơi", None, cx)).child(render_style_sliders(&style.style, cx)))
    }
}
