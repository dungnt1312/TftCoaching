//! "Dòng thời gian" tab of the match modal (needs a recording): one line per round — result, the
//! board that fought, items left on the bench, level, gold, rolls, health and scouting time. A
//! click opens the round in "Chi tiết vòng".

use super::player_match_row::render_unit;
use crate::design_tokens::{radius, text_size, tokens};
use crate::game_icons::{IconKind, game_icon_card};
use crate::screens::player_screen::PlayerScreen;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use tft_core::match_timeline::{MatchTimeline, RoundOutcome, TimelineRound};
use tft_core::meta_snapshot::MetaSnapshot;

const ROUND_W: f32 = 108.;
const ITEMS_W: f32 = 96.;
const NUM_W: f32 = 46.;
const HEALTH_W: f32 = 76.;
const ITEM_PX: f32 = 20.;
/// Copies of one item drawn (the rest is in "Chi tiết vòng").
const MAX_ITEMS: usize = 8;

/// "Thắng" / "Thua" / "Hòa" + colour.
pub(crate) fn outcome_text(outcome: Option<RoundOutcome>, cx: &App) -> (&'static str, Hsla) {
    let tk = tokens(cx);
    match outcome {
        Some(RoundOutcome::Win) => ("Thắng", tk.success),
        Some(RoundOutcome::Loss) => ("Thua", tk.danger),
        None => ("–", tk.text_tertiary),
    }
}

/// Bench items the app knows, one entry per copy (removers, reforgers… have no icon or use here).
pub(crate) fn bench_items<'a>(snapshot: &MetaSnapshot, r: &'a TimelineRound) -> Vec<&'a str> {
    r.item_bench.iter().filter(|(id, _)| snapshot.items.contains_key(id)).flat_map(|(id, n)| std::iter::repeat_n(id.as_str(), *n as usize)).collect()
}

impl PlayerScreen {
    pub(crate) fn render_timeline_table(&self, snapshot: &MetaSnapshot, t: &MatchTimeline, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let head = |text: &'static str, w: Option<f32>| {
            let d = div().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(text);
            match w {
                Some(w) => d.flex_none().w(px(w)),
                None => d.flex_1().min_w_0(),
            }
        };
        let header = h_flex()
            .gap(px(10.))
            .px(px(12.))
            .pb(px(4.))
            .child(head("Vòng", Some(ROUND_W)))
            .child(head("Đội hình", None))
            .child(head("Đồ chờ", Some(ITEMS_W)))
            .child(head("Cấp", Some(NUM_W)))
            .child(head("Vàng", Some(NUM_W)))
            .child(head("Roll", Some(NUM_W)))
            .child(head("Máu", Some(HEALTH_W)))
            .child(head("Thăm dò", Some(NUM_W + 6.)));
        let mut level_before = 0;
        let rows: Vec<Stateful<Div>> = t
            .rounds
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let levelled = std::mem::replace(&mut level_before, r.level) < r.level && i > 0;
                timeline_row(snapshot, i, r, levelled, cx).on_click(cx.listener(move |this, _, _, cx| this.select_round(i, cx)))
            })
            .collect();
        v_flex().child(header).child(v_flex().gap(px(4.)).children(rows))
    }
}

fn timeline_row(snapshot: &MetaSnapshot, i: usize, r: &TimelineRound, levelled: bool, cx: &App) -> Stateful<Div> {
    let tk = tokens(cx);
    let (result, color) = outcome_text(r.outcome, cx);
    let number = |text: String, strong: bool| {
        div()
            .flex_none()
            .w(px(NUM_W))
            .text_size(px(text_size::caption()))
            .font_weight(if strong { FontWeight::BOLD } else { FontWeight::NORMAL })
            .text_color(if strong { tk.text } else { tk.text_secondary })
            .child(text)
    };
    let lost = r.health_lost();
    let opponent = if r.pvp { r.opponent_name().to_string() } else { "Quái".to_string() };
    h_flex()
        .id(SharedString::from(format!("pm-tl-{i}")))
        .items_center()
        .gap(px(10.))
        .px(px(12.))
        .py(px(4.))
        .min_h(px(44.))
        .rounded(px(radius::MD))
        .border_1()
        .border_color(tk.border)
        .bg(tk.surface)
        .cursor_pointer()
        .hover(|s| s.bg(tk.hover))
        .child(
            v_flex()
                .flex_none()
                .w(px(ROUND_W))
                .child(
                    h_flex()
                        .items_baseline()
                        .gap(px(6.))
                        .child(div().text_size(px(text_size::body())).font_weight(FontWeight::BOLD).child(r.label.clone()))
                        .child(div().text_size(px(text_size::micro())).font_weight(FontWeight::SEMIBOLD).text_color(color).child(result)),
                )
                .child(div().truncate().text_size(px(text_size::micro())).text_color(tk.text_tertiary).child(opponent)),
        )
        .child(h_flex().flex_1().min_w_0().flex_wrap().gap(px(3.)).children(r.board.iter().enumerate().map(|(s, u)| render_unit(snapshot, &format!("tl-{i}"), s, &u.unit, cx))))
        .child(
            h_flex()
                .flex_none()
                .w(px(ITEMS_W))
                .flex_wrap()
                .gap(px(2.))
                .children(bench_items(snapshot, r).into_iter().take(MAX_ITEMS).enumerate().map(|(s, item)| game_icon_card(snapshot, IconKind::Item, item, ITEM_PX, &format!("tl-item-{i}-{s}"), cx))),
        )
        .child(number(if levelled { format!("{} ↑", r.level) } else { r.level.to_string() }, levelled))
        .child(number(r.gold.map_or("–".into(), |g| g.to_string()), r.gold.is_some_and(|g| g >= 50)))
        .child(number(if r.rolls > 0 { r.rolls.to_string() } else { "–".into() }, r.rolls > 0))
        .child(
            h_flex()
                .flex_none()
                .w(px(HEALTH_W))
                .items_baseline()
                .gap(px(5.))
                .text_size(px(text_size::caption()))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(r.health.to_string()))
                .children((lost > 0).then(|| div().text_size(px(text_size::micro())).text_color(tk.danger).child(format!("−{lost}")))),
        )
        .child(number(if r.scouting_ms >= 100 { format!("{:.1}s", f64::from(r.scouting_ms) / 1000.).replace('.', ",") } else { "–".into() }, false).w(px(NUM_W + 6.)))
}
