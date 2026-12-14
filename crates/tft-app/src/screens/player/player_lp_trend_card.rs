//! "Biến Động ĐNG · Xếp Hạng" of the player page: LP line chart of the current set with tier
//! gridlines (G4, G3, … from `rating_tick`) and a "dd/mm" date axis, plus the window chips
//! ("100 trận"…).

use super::super::PlayerScreen;
use super::player_rank_format::{localize_rank, rating_tick, signed_lp};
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

    /// The window that is really drawn: one at least as long as the season is the season, so its
    /// chip is hidden and "Cả mùa" is the selected one (33 games: only "20 trận" | "Cả mùa").
    fn effective(self, season_games: u32) -> LpWindow {
        if self.games().is_some_and(|n| n >= season_games) { LpWindow::Season } else { self }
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
    // Up to the next gridline only: a peak exactly on one does not add an empty band above it.
    let hi = ((max + step - 1).div_euclid(step) * step).max(lo + step);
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
                title: SharedString::from(if day.is_empty() { format!("Sau {} trận", p.games) } else { format!("{day} · sau {} trận", p.games) }),
                value: SharedString::from(dng_label(&localize_rank(&p.rating_text))),
            }
        })
        .collect()
}

impl PlayerScreen {
    /// Header + chart; the caller puts it inside the right-hand card.
    pub(crate) fn render_lp_trend(&self, profile: &PlayerProfile, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let season_games = profile.lp_history.iter().map(|p| p.games).max().unwrap_or(0);
        let window = self.lp_window.effective(season_games);
        let points = lp_window_points(&profile.lp_history, window);
        // Net change over the window, next to the title ("+561 ĐNG").
        let delta = (points.len() >= 2).then(|| points[points.len() - 1].rating_numeric - points[0].rating_numeric).map(|d| {
            let color = if d > 0 { tk.success } else if d < 0 { tk.danger } else { tk.text_secondary };
            div().text_size(px(text_size::caption())).font_weight(FontWeight::SEMIBOLD).text_color(color).child(format!("{} ĐNG", signed_lp(d)))
        });
        let chips = LpWindow::ALL.iter().filter(|w| w.effective(season_games) == **w).map(|&w| {
            let variant = if w == window { ButtonVariant::Selected } else { ButtonVariant::Secondary };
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
                        // Every point is a tick: `chart_points` already leaves most labels empty. A
                        // fixed tick count picked 12 evenly spread points, which rarely are the
                        // first game of a day, so the dates disappeared (2 labels for 33 games).
                        .tick_margin(1)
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
            .child(h_flex().flex_wrap().justify_between().items_center().gap(px(8.)).child(h_flex().items_baseline().gap(px(8.)).child(section_title("Biến Động ĐNG", Some("Xếp hạng".into()), cx)).children(delta)).child(h_flex().gap(px(4.)).children(chips)))
            .child(body)
    }
}

#[cfg(test)]
mod tests {
    // Explicit imports: a glob would pull in gpui's `test` macro and shadow `#[test]`.
    use super::{LpPoint, LpWindow, chart_points, lp_domain, lp_window_points};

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
    fn window_longer_than_the_season_is_the_season() {
        assert!(LpWindow::Last100.effective(33) == LpWindow::Season);
        assert!(LpWindow::Last50.effective(50) == LpWindow::Season);
        assert!(LpWindow::Last20.effective(33) == LpWindow::Last20);
    }

    #[test]
    fn each_day_of_a_week_gets_a_date_label() {
        const DAY_MS: u64 = 86_400_000;
        // 33 games over 8 days (4 a day), like the profile that showed only two dates.
        let points: Vec<LpPoint> = (0..33).map(|g| LpPoint { timestamp_ms: 1_796_644_800_000 + (g / 4) as u64 * DAY_MS, ..pt(g + 1, 1200 + g as i32 * 10) }).collect();
        let labels = chart_points(&points).into_iter().filter(|p| !p.axis_label.is_empty()).count();
        assert!(labels >= 8, "{labels} date labels");
    }

    #[test]
    fn peak_on_a_gridline_adds_no_empty_band() {
        assert_eq!(lp_domain(&[pt(1, 1300), pt(2, 1500)]).1, 1500.);
        assert_eq!(lp_domain(&[pt(1, 1400), pt(2, 1400)]).1, 1500.);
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
