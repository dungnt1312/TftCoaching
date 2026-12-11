//! Extra statistics appended to "Tộc hệ & Thống kê": level distribution at the end of the game and
//! the daily average-place trend.

use super::detail_widgets::{bar, muted, muted_fixed, section, tip};
use crate::design_tokens::{text_size, tokens};
use crate::format_helpers::{avg_place, fmt_games, pct};
use super::comp_detail_view::CompDetailView;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::comp_details::CompDetails;
use tft_core::meta_snapshot::MetaComp;

impl CompDetailView {
    /// "Cấp khi kết thúc ván" bars + the per-day trend (each hidden when the data is thin).
    pub(crate) fn render_stats_extras(&self, comp: &MetaComp, d: &CompDetails, cx: &App) -> Vec<Div> {
        let tk = tokens(cx);
        let mut out = Vec::new();
        let total: f64 = d.final_levels.iter().map(|l| l.games).sum();
        if total > 0. {
            let max_share = d.final_levels.iter().map(|l| l.games / total).fold(0., f64::max);
            out.push(section("Cấp khi kết thúc ván", cx).children(d.final_levels.iter().filter(|l| l.games / total >= 0.005).map(|l| {
                let share = l.games / total;
                h_flex()
                    .gap(px(8.))
                    .items_center()
                    .child(div().flex_none().w(px(48.)).text_size(px(text_size::caption())).child(format!("Cấp {}", l.level)))
                    .child(bar(if max_share > 0. { share / max_share } else { 0. }, 200., tk.accent_text, cx))
                    .child(div().flex_none().w(px(36.)).text_size(px(text_size::caption())).child(pct(share)))
                    .child(muted_fixed(format!("TB {} · {} trận", avg_place(l.avg_place), fmt_games(l.games)), cx))
            })));
        }
        if d.trends.len() >= 2 {
            out.push(self.render_trend(comp, d, cx));
        }
        out
    }

    /// One column per day: average place, a bar (taller = better placement) and the date.
    fn render_trend(&self, comp: &MetaComp, d: &CompDetails, cx: &App) -> Div {
        let tk = tokens(cx);
        let (min, max) = d.trends.iter().fold((f64::MAX, f64::MIN), |(lo, hi), t| (lo.min(t.avg_place), hi.max(t.avg_place)));
        let span = (max - min).max(0.05);
        let summary = match comp.trend {
            Some(delta) if delta <= -0.05 => format!("3 ngày gần đây tốt hơn {:.2} hạng so với trước đó", -delta),
            Some(delta) if delta >= 0.05 => format!("3 ngày gần đây tệ hơn {:.2} hạng so với trước đó", delta),
            Some(_) => "Ổn định so với các ngày trước".to_string(),
            None => String::new(),
        };
        section("Xu hướng hạng TB theo ngày", cx)
            .child(h_flex().gap(px(6.)).items_end().children(d.trends.iter().map(|t| {
                // 8..48 px: the best day is tallest.
                let height = 8. + 40. * (1. - (t.avg_place - min) / span) as f32;
                v_flex()
                    .flex_none()
                    .w(px(52.))
                    .items_center()
                    .gap(px(3.))
                    .child(div().text_size(px(text_size::micro())).child(avg_place(t.avg_place)))
                    .child(tip(
                        SharedString::from(format!("trend-day-{}-{}", comp.id, t.day)),
                        div().w(px(22.)).h(px(height)).rounded(px(3.)).bg(tk.accent_text),
                        format!("{}: hạng TB {}, {} trận", t.day, avg_place(t.avg_place), fmt_games(t.games)),
                    ))
                    .child(div().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(t.day.clone()))
            })))
            .when(!summary.is_empty(), |s| s.child(muted(summary, cx)))
    }
}
