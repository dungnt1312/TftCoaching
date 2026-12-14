//! "Biến Động ĐNG · Xếp Hạng" of the player page: LP line chart of the current set with tier
//! gridlines (G4, G3, … from `rating_tick`) and a "dd/mm" date axis, plus the window chips
//! ("100 trận"…).

use super::super::PlayerScreen;
use super::player_rank_format::{localize_rank, rating_tick};
use super::player_time_format::format_day_month;
use super::player_profile_card::dng_label;
use crate::ui::ui_layout::section_title;
use crate::design_tokens::{text_size, tokens};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, ui_button};
use gpui_kit::component::chart::LineChart;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use tft_core::player_profile::{LpPoint, PlayerProfile};

const CHART_H: f32 = 320.;
/// Narrower than this the chart wraps under "20 Trận Gần Nhất".
pub(crate) const LP_CHART_MIN_W: f32 = 320.;
/// Gridline spacings tried in order (a tier is 400 rating points, a division 100).
const STEPS: [i32; 5] = [100, 200, 400, 800, 1600];
/// Most gridlines the chart should have.
const MAX_DIVISIONS: i32 = 5;

/// How many latest ranked games the LP chart covers.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum LpWindow {
    Last20,
    Last50,
    Last100,
    Season,
}

impl LpWindow {
    pub(crate) const ALL: [LpWindow; 4] = [LpWindow::Last20, LpWindow::Last50, LpWindow::Last100, LpWindow::Season];

    fn games(self) -> Option<u32> {
        match self {
            LpWindow::Last20 => Some(20),
            LpWindow::Last50 => Some(50),
            LpWindow::Last100 => Some(100),
            LpWindow::Season => None,
        }
    }

    fn label(self) -> &'static str {
        match self {
            LpWindow::Last20 => "20 trận",
            LpWindow::Last50 => "50 trận",
            LpWindow::Last100 => "100 trận",
            LpWindow::Season => "Cả mùa",
        }
    }
}

/// Snapshots (oldest first) of the newest `window` ranked games.
pub(crate) fn lp_window_points(history: &[LpPoint], window: LpWindow) -> Vec<LpPoint> {
    let newest = history.iter().map(|p| p.games).max().unwrap_or(0);
    let from = window.games().map_or(0, |n| newest.saturating_sub(n));
    history.iter().filter(|p| p.games > from).cloned().collect()
}

/// Y domain rounded to whole gridline steps (so ticks land on divisions) + the tick count.
fn lp_domain(points: &[LpPoint]) -> (f64, f64, usize) {
    let min = points.iter().map(|p| p.rating_numeric).min().unwrap_or(0);
    let max = points.iter().map(|p| p.rating_numeric).max().unwrap_or(0);
    let step = STEPS.iter().copied().find(|s| ((max - min) / s) + 2 <= MAX_DIVISIONS).unwrap_or(STEPS[STEPS.len() - 1]);
    let lo = (min.div_euclid(step) * step).max(0);
    let hi = (max.div_euclid(step) + 1) * step;
    (lo as f64, hi as f64, ((hi - lo) / step + 1) as usize)
}

/// One chart point with its texts prepared (the chart only gets `&T` per point).
struct ChartPoint {
    /// "07/12" on the first point of a day, empty on the rest (no repeated date labels).
    axis_label: String,
    rating: i32,
    title: SharedString,
    value: SharedString,
}

/// Most date labels on the x axis; a new day closer than `len / MAX_X_LABELS` points to the
/// previous label stays unlabelled (two days of few games used to print "04/1205/12").
const MAX_X_LABELS: usize = 8;

fn chart_points(points: &[LpPoint]) -> Vec<ChartPoint> {
    let mut last_day = String::new();
    let min_gap = (points.len() / MAX_X_LABELS).max(1);
    let mut last_labelled: Option<usize> = None;
    points
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let day = format_day_month(p.timestamp_ms);
            let far_enough = last_labelled.is_none_or(|j| i - j >= min_gap);
            let axis_label = if day.is_empty() {
                p.games.to_string()
            } else if day != last_day && far_enough {
                last_labelled = Some(i);
                day.clone()
            } else {
                String::new()
            };
            last_day = day.clone();
            ChartPoint {
                axis_label,
                rating: p.rating_numeric,
                title: SharedString::from(format!("{day} · sau {} trận", p.games)),
                value: SharedString::from(dng_label(&localize_rank(&p.rating_text))),
            }
        })
        .collect()
}

impl PlayerScreen {
    /// Header + chart; the caller puts it inside the right-hand card.
    pub(crate) fn render_lp_trend(&self, profile: &PlayerProfile, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let points = lp_window_points(&profile.lp_history, self.lp_window);
        let chips = LpWindow::ALL.iter().map(|&w| {
            let variant = if w == self.lp_window { ButtonVariant::Selected } else { ButtonVariant::Secondary };
            ui_button(SharedString::from(format!("player-lp-window-{}", w.label())), variant, ButtonSize::Sm, false, false, cx).child(w.label()).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.lp_window = w;
                    cx.notify();
                },
            ))
        });
        let body = if points.len() < 2 {
            div().h(px(CHART_H)).flex().items_center().justify_center().text_size(px(text_size::body())).text_color(tk.text_secondary).child("Chưa đủ dữ liệu ĐNG mùa này.").into_any_element()
        } else {
            let (lo, hi, ticks) = lp_domain(&points);
            let data = chart_points(&points);
            div()
                .h(px(CHART_H))
                .child(
                    LineChart::new(data)
                        .y_domain(lo, hi)
                        .id("player-lp-chart")
                        .x(|p: &ChartPoint| p.axis_label.clone())
                        .y(|p: &ChartPoint| p.rating as f64)
                        .stroke(tk.fb_blue)
                        .linear()
                        .y_axis(true)
                        .grid(true)
                        .x_tick_count(12)
                        .y_tick_count(ticks)
                        .y_tick_format(rating_tick)
                        .tooltip_title(|p: &ChartPoint| p.title.clone())
                        .tooltip_value(|p: &ChartPoint, _| p.value.clone()),
                )
                .into_any_element()
        };
        v_flex()
            .flex_1()
            .min_w(px(LP_CHART_MIN_W))
            .gap(px(10.))
            .child(h_flex().flex_wrap().justify_between().items_center().gap(px(8.)).child(section_title("Biến Động ĐNG", Some("Xếp hạng".into()), cx)).child(h_flex().gap(px(4.)).children(chips)))
            .child(body)
    }
}

#[cfg(test)]
mod tests {
    // Explicit imports: a glob would pull in gpui's `test` macro and shadow `#[test]`.
    use super::{LpPoint, LpWindow, lp_domain, lp_window_points};

    fn pt(games: u32, rating: i32) -> LpPoint {
        LpPoint { games, rating_text: String::new(), rating_numeric: rating, timestamp_ms: 0 }
    }

    #[test]
    fn window_keeps_the_newest_games() {
        let history: Vec<LpPoint> = (1..=120).map(|g| pt(g, 1000 + g as i32)).collect();
        assert_eq!(lp_window_points(&history, LpWindow::Last20).len(), 20);
        assert_eq!(lp_window_points(&history, LpWindow::Last100).first().map(|p| p.games), Some(21));
        assert_eq!(lp_window_points(&history, LpWindow::Season).len(), 120);
    }

    #[test]
    fn domain_lands_on_division_steps() {
        let d = lp_domain(&[pt(1, 1320), pt(2, 1471)]);
        assert_eq!(d.0, 1300.);
        assert_eq!(d.1, 1500.);
        assert_eq!(d.2, 3);
    }

    #[test]
    fn wide_range_uses_wider_steps() {
        let d = lp_domain(&[pt(1, 1000), pt(2, 2300)]);
        assert_eq!(d.2 as f64, (d.1 - d.0) / 400. + 1.);
    }
}
