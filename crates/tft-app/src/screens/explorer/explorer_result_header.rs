//! Headline numbers of the current query: games, average placement (coloured), top 4 %, win %
//! and the 1st..8th placement distribution, plus sample-size / filter notes.

use super::super::ExplorerScreen;
use crate::design_tokens::{radius, text_size, tokens};
use crate::format_helpers::{avg_place, fmt_games, pct1};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::metatft_explorer_result::ExplorerResult;

/// Under this many games the numbers are too noisy to trust.
const SMALL_SAMPLE: u64 = 100;

/// Average placement colour: good ≤ 4.2, bad ≥ 4.8 (the average of a lobby is 4.5).
pub fn place_color(avg: f64, cx: &App) -> Hsla {
    let tk = tokens(cx);
    if avg <= 4.2 { tk.success } else if avg >= 4.8 { tk.danger } else { tk.text }
}

impl ExplorerScreen {
    fn stat_block(&self, label: &str, value: String, color: Hsla, cx: &App) -> Div {
        let tk = tokens(cx);
        v_flex()
            .gap(px(2.))
            .min_w(px(96.))
            .child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(label.to_string()))
            .child(div().text_size(px(text_size::title())).font_weight(FontWeight::BOLD).text_color(color).child(value))
    }

    /// 8 columns, height ∝ share of boards; top 4 in blue, the rest muted.
    fn placement_bars(&self, result: &ExplorerResult, cx: &App) -> Div {
        let tk = tokens(cx);
        let games = result.stats.games.max(1) as f64;
        let max = result.stats.placements.iter().copied().max().unwrap_or(1).max(1) as f64;
        h_flex().items_end().gap(px(6.)).children(result.stats.placements.iter().enumerate().map(|(i, n)| {
            v_flex()
                .items_center()
                .gap(px(2.))
                .child(div().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(format!("{:.0}%", *n as f64 / games * 100.)))
                .child(div().w(px(22.)).h(px((*n as f64 / max * 44.).max(2.) as f32)).rounded(px(3.)).bg(if i < 4 { tk.fb_blue } else { tk.text_disabled }))
                .child(div().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(format!("{}", i + 1)))
        }))
    }

    pub(crate) fn render_result_header(&self, result: &ExplorerResult, cx: &App) -> Div {
        let tk = tokens(cx);
        let s = &result.stats;
        let note = |text: &str| div().text_size(px(text_size::caption())).text_color(tk.warning).child(text.to_string());
        v_flex()
            .gap(px(8.))
            .p(px(14.))
            .rounded(px(radius::LG))
            .border_1()
            .border_color(tk.border)
            .bg(tk.surface_subtle)
            .child(
                h_flex()
                    .items_end()
                    .flex_wrap()
                    .gap(px(28.))
                    .child(self.stat_block("Số trận", fmt_games(s.games as f64), tk.text, cx))
                    .child(self.stat_block("Hạng TB", if s.games > 0 { avg_place(s.avg_place) } else { "-".into() }, place_color(s.avg_place, cx), cx))
                    .child(self.stat_block("Top 4", pct1(s.top4), tk.text, cx))
                    .child(self.stat_block("Nhất", pct1(s.win), tk.text, cx))
                    .child(div().ml_auto().child(self.placement_bars(result, cx))),
            )
            .when(s.games == 0, |d| d.child(note("Không có trận nào khớp tổ hợp này. Thử bớt điều kiện hoặc hạ mức sao / mốc tộc hệ.")))
            .when(s.games > 0 && s.games < SMALL_SAMPLE, |d| d.child(note("Mẫu rất nhỏ (dưới 100 trận): số liệu chưa đáng tin.")))
            .when(result.filter_adjusted, |d| d.child(note("MetaTFT đã nới bộ lọc rank vì mẫu của tổ hợp này quá ít.")))
            .when(!result.missing.is_empty(), |d| d.child(note(&format!("Chưa tải được bảng: {}.", result.missing.join(", ")))))
    }
}
