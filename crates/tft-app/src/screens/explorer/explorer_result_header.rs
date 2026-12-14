//! "Kết quả" of the query, MetaTFT's three blocks: the conditions as icons, the overall numbers
//! (avg place, top 4, win, games + share of every game) and the 1st..8th placement bars, plus
//! sample-size / filter notes.

use super::super::ExplorerScreen;
use super::explorer_games_tab::placement_color;
use super::explorer_stat_cells::{place_heat, top4_heat, win_heat};
use crate::design_tokens::{radius, text_size, tokens};
use crate::format_helpers::{avg_place, fmt_count, pct1};
use crate::game_icons::{IconKind, game_icon};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::metatft_explorer_result::ExplorerResult;

/// Under this many games the numbers are too noisy to trust.
const SMALL_SAMPLE: u64 = 100;
const BAR_MAX_H: f64 = 62.;

impl ExplorerScreen {
    /// A titled block of the results row.
    fn result_block(&self, title: &'static str, body: Div, cx: &App) -> Div {
        let tk = tokens(cx);
        v_flex().flex_1().min_w(px(300.)).items_center().gap(px(8.)).child(div().text_size(px(text_size::body())).font_weight(FontWeight::SEMIBOLD).child(title)).child(
            body.w_full().h(px(104.)).p(px(10.)).items_center().justify_center().rounded(px(radius::MD)).bg(tk.fill_secondary.opacity(0.5)),
        )
    }

    /// The conditions as icons; excluded ones are faded with a red frame.
    fn condition_icons(&self, snapshot: &MetaSnapshot, cx: &App) -> Div {
        let tk = tokens(cx);
        let q = &self.query;
        let icon = |kind: IconKind, id: &str, excluded: bool| {
            div().rounded(px(radius::MD)).border_2().border_color(if excluded { tk.danger } else { transparent_black() }).child(game_icon(snapshot, kind, id, 40., cx).when(excluded, |d| d.opacity(0.4)))
        };
        h_flex()
            .flex_wrap()
            .gap(px(6.))
            .children(q.units.iter().map(|u| icon(IconKind::Champion, &u.id, u.excluded)))
            .children(q.traits.iter().map(|t| icon(IconKind::Trait, &t.id, t.excluded)))
            .children(q.items.iter().map(|i| icon(IconKind::Item, &i.item, i.excluded)))
            .children(q.level.map(|l| div().text_size(px(text_size::headline())).font_weight(FontWeight::SEMIBOLD).child(format!("Cấp {l}"))))
            .when(q.is_empty(), |d| d.child(div().text_size(px(text_size::body())).text_color(tk.text_secondary).child("Toàn bộ trận")))
    }

    fn overall_numbers(&self, result: &ExplorerResult, cx: &App) -> Div {
        let tk = tokens(cx);
        let s = &result.stats;
        let number = |label: &'static str, value: String, color: Hsla| {
            v_flex()
                .items_center()
                .child(div().text_size(px(text_size::title())).font_weight(FontWeight::BOLD).text_color(color).child(value))
                .child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(label))
        };
        // Not comparable once MetaTFT widened the rank filter.
        let share = result.sample_games.filter(|_| !result.filter_adjusted).map(|all| pct1(s.games as f64 / all as f64));
        let has = s.games > 0;
        let shown = |text: String, color: Hsla| if has { (text, color) } else { ("—".to_string(), tk.text_secondary) };
        let (avg, avg_color) = shown(avg_place(s.avg_place), place_heat(s.avg_place));
        let (top4, top4_color) = shown(pct1(s.top4), top4_heat(s.top4));
        let (win, win_color) = shown(pct1(s.win), win_heat(s.win));
        h_flex().gap(px(20.)).child(number("Hạng TB", avg, avg_color)).child(number("Top 4", top4, top4_color)).child(number("Nhất", win, win_color)).child(
            v_flex()
                .items_center()
                .child(
                    h_flex()
                        .items_baseline()
                        .gap(px(4.))
                        .child(div().text_size(px(text_size::title())).font_weight(FontWeight::BOLD).child(fmt_count(s.games)))
                        .children(share.map(|p| div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(p))),
                )
                .child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child("Số ván")),
        )
    }

    /// 8 columns, height ∝ boards that finished there.
    fn placement_bars(&self, result: &ExplorerResult, cx: &App) -> Div {
        let tk = tokens(cx);
        let max = result.stats.placements.iter().copied().max().unwrap_or(1).max(1) as f64;
        h_flex().items_end().justify_center().gap(px(3.)).children(result.stats.placements.iter().enumerate().map(|(i, n)| {
            v_flex()
                .flex_1()
                .max_w(px(52.))
                .h_full()
                .justify_end()
                .items_center()
                .gap(px(1.))
                .child(div().text_size(px(9.)).line_height(px(11.)).text_color(tk.text_secondary).child(fmt_count(*n)))
                .child(
                    div()
                        .w_full()
                        .h(px((*n as f64 / max * BAR_MAX_H).max(15.) as f32))
                        .flex()
                        .items_end()
                        .justify_center()
                        .bg(placement_color(i + 1))
                        .text_size(px(text_size::micro()))
                        .line_height(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(0x16181c))
                        .child((i + 1).to_string()),
                )
        }))
    }

    pub(crate) fn render_result_header(&self, snapshot: &MetaSnapshot, result: &ExplorerResult, cx: &App) -> Div {
        let tk = tokens(cx);
        let s = &result.stats;
        let note = |text: &str| div().text_size(px(text_size::caption())).text_color(tk.warning).child(text.to_string());
        v_flex()
            .gap(px(10.))
            .child(
                h_flex()
                    .items_start()
                    .flex_wrap()
                    .gap(px(12.))
                    .child(self.result_block("Điều kiện của bạn", self.condition_icons(snapshot, cx), cx))
                    .child(self.result_block("Tổng quan", self.overall_numbers(result, cx), cx))
                    .child(self.result_block("Phân bố hạng", self.placement_bars(result, cx), cx)),
            )
            .when(s.games == 0, |d| d.child(note("Không có trận nào khớp tổ hợp này. Thử bớt điều kiện hoặc hạ mức sao / mốc tộc hệ.")))
            .when(s.games > 0 && s.games < SMALL_SAMPLE, |d| d.child(note("Mẫu rất nhỏ (dưới 100 trận): số liệu chưa đáng tin.")))
            .when(result.filter_adjusted, |d| d.child(note("MetaTFT đã nới bộ lọc rank vì mẫu của tổ hợp này quá ít.")))
            .when(!result.missing.is_empty(), |d| d.child(note(&format!("Chưa tải được bảng: {}.", result.missing.join(", ")))))
    }
}
