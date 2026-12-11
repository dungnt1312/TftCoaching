//! "Insight" tab of the "Người chơi" page: placement trend (rolling average of 5), streaks, best /
//! worst game, comps played vs their meta average, and placement by final level, by stage reached
//! and by patch — all over the current queue + window filter.

use super::player_overview_cards::panel;
use super::player_rank_format::{avg_place_color, format_ago, placement_color, signed_lp};
use crate::app_navigation::NavTarget;
use crate::comp_view_parts::link;
use crate::design_tokens::{radius, text_size, tokens};
use crate::format_helpers::avg_place;
use gpui_kit::component::chart::LineChart;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::metatft_client::now_ms;
use tft_core::player_history_insights::{Bucket, CompBucket, HistoryInsights, TrendPoint};
use tft_core::player_profile::PlayerMatch;

const TREND_H: f32 = 170.;
const MAX_COMPS: usize = 10;

/// `matches` = the filtered window (newest first), the slice `ins` was computed from.
pub(crate) fn render_history_insights(snapshot: &MetaSnapshot, ins: &HistoryInsights, matches: &[&PlayerMatch], cx: &App) -> Div {
    let tk = tokens(cx);
    if ins.trend.is_empty() {
        return div().p(px(12.)).text_color(tk.text_secondary).child("Chưa có trận nào cho bộ lọc này.");
    }
    v_flex()
        .gap(px(12.))
        .child(h_flex().flex_wrap().items_start().gap(px(12.)).child(render_trend(&ins.trend, cx)).child(render_streaks(ins, matches, cx)))
        .child(render_comps(snapshot, &ins.comps, cx))
        .child(
            h_flex()
                .flex_wrap()
                .items_start()
                .gap(px(12.))
                .child(render_buckets("Theo cấp cuối trận", &ins.by_level, cx))
                .child(render_buckets("Theo giai đoạn trụ được", &ins.by_stage, cx))
                .child(render_buckets("Theo phiên bản", &ins.by_patch, cx)),
        )
}

/// Rolling average (lower = better, drawn upside down so "up" means improving) + last placements.
fn render_trend(trend: &[TrendPoint], cx: &App) -> Div {
    let tk = tokens(cx);
    let points: Vec<(usize, TrendPoint)> = trend.iter().cloned().enumerate().collect();
    let chart = (points.len() >= 2).then(|| {
        div().h(px(TREND_H)).child(
            LineChart::new(points)
                .id("player-trend-chart")
                .x(|(i, _): &(usize, TrendPoint)| (i + 1).to_string())
                .y(|(_, p): &(usize, TrendPoint)| 9. - p.rolling_avg)
                .y_domain(1., 8.)
                .stroke(tk.fb_blue)
                .linear()
                .y_axis(true)
                // Whole placements 1..8 on the (flipped) axis.
                .y_tick_count(8)
                .y_tick_format(|v| format!("{:.0}", 9. - v))
                .x_tick_count(6)
                .tooltip_title(|(i, p): &(usize, TrendPoint)| SharedString::from(format!("Trận {} · hạng {}", i + 1, p.placement)))
                .tooltip_value(|(_, p): &(usize, TrendPoint), _| SharedString::from(format!("TB 5 trận: {:.2}", p.rolling_avg))),
        )
    });
    let strip = h_flex().flex_wrap().gap(px(3.)).children(trend.iter().rev().take(20).map(|p| {
        div()
            .flex()
            .size(px(18.))
            .items_center()
            .justify_center()
            .rounded(px(3.))
            .bg(placement_color(p.placement))
            .text_color(tk.white)
            .text_size(px(10.))
            .font_weight(FontWeight::BOLD)
            .child(p.placement.to_string())
    }));
    panel("Xu hướng hạng (TB 5 trận gần nhất, lên = tốt hơn)", cx)
        .flex_1()
        .min_w(px(360.))
        .children(chart)
        .child(div().text_size(px(text_size::micro())).text_color(tk.text_secondary).child("20 trận gần nhất (mới → cũ)"))
        .child(strip)
}

fn render_streaks(ins: &HistoryInsights, matches: &[&PlayerMatch], cx: &App) -> Div {
    let tk = tokens(cx);
    let s = &ins.streaks;
    let current = match s.current {
        n if n > 0 => (format!("{n} trận Top 4"), tk.success),
        n if n < 0 => (format!("{} trận Bot 4", -n), tk.danger),
        _ => ("—".to_string(), tk.text),
    };
    let line = |label: &str, value: String, color: Hsla| {
        h_flex()
            .justify_between()
            .gap(px(12.))
            .text_size(px(text_size::caption()))
            .child(div().text_color(tk.text_secondary).child(label.to_string()))
            .child(div().font_weight(FontWeight::SEMIBOLD).text_color(color).child(value))
    };
    let now = now_ms();
    let game_line = |label: &str, index: Option<usize>| {
        index.and_then(|i| matches.get(i)).map(|m| {
            let mut text = format!("#{} · {}", m.placement, format_ago(m.timestamp_ms, now));
            if let Some(d) = m.lp_delta {
                text.push_str(&format!(" · {} LP", signed_lp(d)));
            }
            line(label, text, placement_color(m.placement))
        })
    };
    panel("Chuỗi & điểm nhấn", cx)
        .w(px(300.))
        .flex_none()
        .child(line("Chuỗi hiện tại", current.0, current.1))
        .child(line("Chuỗi Top 4 dài nhất", format!("{} trận", s.best_top4), tk.success))
        .child(line("Chuỗi Bot 4 dài nhất", format!("{} trận", s.worst_bot4), tk.danger))
        .children(game_line("Trận tốt nhất", ins.best_game))
        .children(game_line("Trận tệ nhất", ins.worst_game))
}

fn render_comps(snapshot: &MetaSnapshot, comps: &[CompBucket], cx: &App) -> Div {
    let tk = tokens(cx);
    let head = |w: f32, text: &'static str| div().w(px(w)).flex_none().text_right().child(text);
    let header = h_flex()
        .gap(px(8.))
        .text_size(px(text_size::micro()))
        .text_color(tk.text_tertiary)
        .child(div().flex_1().child("Đội hình"))
        .child(head(44., "Trận"))
        .child(head(50., "TB"))
        .child(head(50., "Top 4"))
        .child(head(70., "TB meta"))
        .child(head(64., "So meta"));
    let rows = comps.iter().take(MAX_COMPS).enumerate().map(|(i, c)| {
        let num = |w: f32, text: String| div().w(px(w)).flex_none().text_right().child(text);
        let title = match c.comp.and_then(|index| snapshot.comps.get(index)) {
            Some(comp) => {
                link(SharedString::from(format!("hist-comp-{i}")), NavTarget::Comp(comp.id.clone()), div().px(px(4.)).child(comp.title.clone())).into_any_element()
            }
            None => div().px(px(4.)).text_color(tk.text_secondary).child("Ngoài meta").into_any_element(),
        };
        let diff = c.meta_avg_place.map(|meta| c.avg_place - meta);
        h_flex()
            .items_center()
            .gap(px(8.))
            .text_size(px(text_size::caption()))
            .child(div().flex_1().min_w_0().overflow_hidden().child(title))
            .child(num(44., c.games.to_string()).text_color(tk.text_secondary))
            .child(num(50., avg_place(c.avg_place)).font_weight(FontWeight::SEMIBOLD).text_color(avg_place_color(c.avg_place)))
            .child(num(50., format!("{:.0}%", c.top4_rate)).text_color(tk.text_secondary))
            .child(num(70., c.meta_avg_place.map(avg_place).unwrap_or_else(|| "—".into())).text_color(tk.text_secondary))
            .child(match diff {
                // Lower placement than the meta = better than average players on it.
                Some(d) => num(64., format!("{:+.2}", d)).text_color(if d <= 0. { tk.success } else { tk.danger }),
                None => num(64., "—".into()).text_color(tk.text_tertiary),
            })
    });
    panel("Đội hình đã chơi (so với trung bình meta — âm là tốt hơn)", cx).child(header).child(v_flex().gap(px(6.)).children(rows))
}

fn render_buckets(title: &str, buckets: &[Bucket], cx: &App) -> Div {
    let tk = tokens(cx);
    let max_games = buckets.iter().map(|b| b.games).max().unwrap_or(1).max(1);
    let rows = buckets.iter().map(|b| {
        h_flex()
            .items_center()
            .gap(px(8.))
            .text_size(px(text_size::caption()))
            .child(div().w(px(96.)).flex_none().child(b.label.clone()))
            .child(
                div().flex_1().h(px(8.)).rounded(px(radius::MD)).bg(tk.track).child(
                    div().h_full().rounded(px(radius::MD)).bg(avg_place_color(b.avg_place)).w(relative(b.games as f32 / max_games as f32)),
                ),
            )
            .child(div().w(px(34.)).flex_none().text_right().text_color(tk.text_secondary).child(b.games.to_string()))
            .child(div().w(px(40.)).flex_none().text_right().font_weight(FontWeight::SEMIBOLD).text_color(avg_place_color(b.avg_place)).child(avg_place(b.avg_place)))
            .child(div().w(px(38.)).flex_none().text_right().text_color(tk.text_secondary).child(format!("{:.0}%", b.top4_rate)))
    });
    panel(title.to_string(), cx)
        .flex_1()
        .min_w(px(280.))
        .child(
            h_flex()
                .gap(px(8.))
                .text_size(px(text_size::micro()))
                .text_color(tk.text_tertiary)
                .child(div().flex_1().child(""))
                .child(div().w(px(34.)).text_right().child("Trận"))
                .child(div().w(px(40.)).text_right().child("TB"))
                .child(div().w(px(38.)).text_right().child("Top 4")),
        )
        .when(buckets.is_empty(), |d| d.child(div().text_color(tk.text_secondary).text_size(px(text_size::caption())).child("Chưa có dữ liệu.")))
        .child(v_flex().gap(px(6.)).children(rows))
}
