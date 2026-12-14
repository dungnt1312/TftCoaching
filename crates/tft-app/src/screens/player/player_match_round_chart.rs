//! Chart of "Tổng kết": every player's place (default) or health after each round. The looked-up
//! player is the only coloured line; the other seven are grey and light up while their name in the
//! list on the right is hovered (8 hues would be unreadable and say nothing). Each round column has
//! a tooltip with the whole standing.

use super::player_rank_format::medal_color;
use crate::design_tokens::{radius, text_size, tokens};
use crate::screens::player_screen::PlayerScreen;
use crate::ui::ui_layout::{section_title, toggle_button, ui_card};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use std::collections::HashMap;
use tft_core::match_timeline::MatchTimeline;
use tft_core::match_timeline_summary::{StandingLine, standing_lines};

const CHART_H: f32 = 232.;
const AXIS_W: f32 = 30.;
const NAMES_W: f32 = 190.;
const AXIS_H: f32 = 20.;
const DOT: f32 = 3.;

/// Places 1–8 sit in the middle of eight equal bands, so the name list lines up with them.
fn place_y(place: u8) -> f32 {
    (f32::from(place.clamp(1, 8)) - 0.5) / 8.
}

/// 100 health on top, 0 at the bottom, with a little air on both ends.
fn health_y(health: u32) -> f32 {
    0.04 + (1. - health.min(100) as f32 / 100.) * 0.92
}

/// A line ready to paint: points as fractions of the plot, colour, width.
struct PaintLine {
    points: Vec<(f32, f32)>,
    color: Hsla,
    width: f32,
}

fn paint_lines(lines: Vec<PaintLine>) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let at = |(fx, fy): (f32, f32)| point(bounds.origin.x + bounds.size.width * fx, bounds.origin.y + bounds.size.height * fy);
            for line in &lines {
                let mut builder = PathBuilder::stroke(px(line.width));
                for (i, p) in line.points.iter().enumerate() {
                    if i == 0 { builder.move_to(at(*p)) } else { builder.line_to(at(*p)) }
                }
                if let (true, Ok(path)) = (line.points.len() > 1, builder.build()) {
                    window.paint_path(path, line.color);
                }
                for p in &line.points {
                    let r = px(line.width.max(1.5) / 2. + DOT - 1.5);
                    let c = at(*p);
                    window.paint_quad(fill(Bounds::new(point(c.x - r, c.y - r), size(r * 2., r * 2.)), line.color).corner_radii(r));
                }
            }
        },
    )
    .absolute()
    .size_full()
}

impl PlayerScreen {
    pub(crate) fn render_standings_chart(&self, t: &MatchTimeline, places: &HashMap<String, u8>, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let by_health = self.timeline.by_health;
        let final_place = |id: &str| places.get(&id.to_lowercase()).copied();
        let mut lines = standing_lines(t, &final_place);
        // Final order; without the lobby: who lasted longest, then the last known place.
        lines.sort_by_key(|l| {
            let &(round, _, place) = l.points.last().unwrap_or(&(0, 0, u8::MAX));
            (final_place(&l.riot_id).unwrap_or(u8::MAX), std::cmp::Reverse(round), place)
        });
        let first = lines.iter().filter_map(|l| l.points.first()).map(|p| p.0).min().unwrap_or(0);
        let rounds = &t.rounds[first.min(t.rounds.len())..];
        let x = |i: usize| (i.saturating_sub(first) as f32 + 0.5) / rounds.len().max(1) as f32;

        let toggles = [(false, "Thứ hạng"), (true, "Máu")].map(|(health, label)| {
            toggle_button(SharedString::from(format!("pm-chart-{label}")), label, by_health == health, false, cx).on_click(cx.listener(move |this, _, _, cx| {
                this.timeline.by_health = health;
                cx.notify();
            }))
        });
        let header = h_flex().justify_between().items_center().child(section_title("Cục diện từng vòng", Some("sau mỗi vòng".into()), cx)).child(h_flex().gap(px(4.)).children(toggles));

        let hovered = self.timeline.hovered.as_deref();
        let color_of = |l: &StandingLine| -> (Hsla, f32, u8) {
            if hovered == Some(l.riot_id.as_str()) {
                (tk.text, 2.5, 2)
            } else if l.riot_id == t.riot_id {
                (tk.accent_text, 3., 1)
            } else {
                (tk.text_tertiary.opacity(0.45), 1.5, 0)
            }
        };
        let mut paint: Vec<(u8, PaintLine)> = lines
            .iter()
            .map(|l| {
                let (color, width, layer) = color_of(l);
                let points = l.points.iter().map(|&(i, health, place)| (x(i), if by_health { health_y(health) } else { place_y(place) })).collect();
                (layer, PaintLine { points, color, width })
            })
            .collect();
        // Emphasized lines last = on top.
        paint.sort_by_key(|(layer, _)| *layer);

        let ticks: Vec<(String, f32)> = if by_health {
            [100, 75, 50, 25, 0].map(|h| (h.to_string(), health_y(h))).to_vec()
        } else {
            (1..=8).map(|p| (p.to_string(), place_y(p))).collect()
        };
        let y_axis = div().relative().flex_none().w(px(AXIS_W)).h(px(CHART_H)).children(ticks.iter().map(|(label, y)| {
            div().absolute().right(px(8.)).top(relative(*y)).mt(px(-7.)).text_size(px(text_size::micro())).text_color(tk.text_tertiary).child(label.clone())
        }));
        let columns = h_flex().absolute().inset_0().items_stretch().children(rounds.iter().enumerate().map(|(i, r)| {
            let index = first + i;
            let mut order: Vec<(u8, u32, &str)> = lines.iter().filter_map(|l| l.points.iter().find(|p| p.0 == index).map(|p| (p.2, p.1, l.riot_id.as_str()))).collect();
            order.sort_unstable();
            let mut tip = format!("Vòng {}", r.label);
            for (place, health, id) in order {
                tip.push_str(&format!("\n{place}. {} · {health} máu", short_name(id)));
            }
            div()
                .id(SharedString::from(format!("pm-chart-col-{index}")))
                .flex_1()
                .h_full()
                .cursor_pointer()
                .hover(|s| s.bg(tk.hover))
                .on_click(cx.listener(move |this, _, _, cx| this.select_round(index, cx)))
                .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
        }));
        let grid = ticks.iter().map(|(_, y)| div().absolute().left_0().right_0().top(relative(*y)).h(px(1.)).bg(tk.divider));
        let plot = div().relative().h(px(CHART_H)).w_full().children(grid).child(paint_lines(paint.into_iter().map(|(_, l)| l).collect())).child(columns);
        // Label the first round of each stage (and every third after it): all of them would collide.
        let x_axis = h_flex().h(px(AXIS_H)).items_end().children(rounds.iter().map(|r| {
            let in_stage: u8 = r.label.split_once('-').and_then(|(_, n)| n.parse().ok()).unwrap_or(0);
            let label = if in_stage % 3 == 1 && in_stage < 7 { r.label.clone() } else { String::new() };
            div().flex_1().flex().justify_center().whitespace_nowrap().text_size(px(text_size::micro())).text_color(tk.text_tertiary).child(label)
        }));

        let names = v_flex().flex_none().w(px(NAMES_W)).h(px(CHART_H)).children(lines.iter().enumerate().map(|(i, l)| {
            let id = l.riot_id.clone();
            let is_me = l.riot_id == t.riot_id;
            let place = final_place(&l.riot_id).unwrap_or(i as u8 + 1);
            h_flex()
                .id(SharedString::from(format!("pm-chart-name-{i}")))
                .h(px(CHART_H / 8.))
                .items_center()
                .gap(px(8.))
                .px(px(8.))
                .rounded(px(radius::MD))
                .hover(|s| s.bg(tk.hover))
                .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                    if *over {
                        this.timeline.hovered = Some(id.clone());
                    } else if this.timeline.hovered.as_ref() == Some(&id) {
                        this.timeline.hovered = None;
                    }
                    cx.notify();
                }))
                .child(div().flex_none().w(px(12.)).h(px(3.)).rounded(px(2.)).bg(color_of(l).0))
                .child(div().flex_none().w(px(12.)).text_size(px(text_size::caption())).font_weight(FontWeight::BOLD).text_color(medal_color(place)).child(place.to_string()))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(text_size::caption()))
                        .font_weight(if is_me { FontWeight::BOLD } else { FontWeight::NORMAL })
                        .text_color(if is_me { tk.text } else { tk.text_secondary })
                        .child(short_name(&l.riot_id).to_string()),
                )
        }));
        let body = h_flex().items_start().child(y_axis).child(v_flex().flex_1().min_w_0().child(plot).child(x_axis)).child(div().w(px(10.)).flex_none()).child(names);
        ui_card(cx).child(header).child(body)
    }
}

/// "Name#TAG" → "Name".
fn short_name(riot_id: &str) -> &str {
    riot_id.rsplit_once('#').map_or(riot_id, |(name, _)| name)
}

#[cfg(test)]
mod tests {
    use super::{health_y, place_y, short_name};

    #[test]
    fn scales_put_better_on_top_and_stay_inside_the_plot() {
        assert!(place_y(1) < place_y(8) && place_y(1) > 0. && place_y(8) < 1.);
        assert!(health_y(100) < health_y(0) && health_y(250) > 0. && health_y(0) < 1.);
        assert_eq!(short_name("A#B#TAG"), "A#B");
    }
}
