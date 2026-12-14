//! "Tổng kết" tab of the match modal (needs a recording): number tiles, the standings chart, how
//! each part of the game went (win rate + top damage champion) and the loss that cost the most
//! health with both boards.

use super::player_match_detail_panel::stat_tile;
use super::player_match_row::render_unit;
use crate::design_tokens::{text_size, tokens};
use crate::game_icons::{IconKind, game_icon_card};
use crate::screens::player_screen::PlayerScreen;
use crate::ui::ui_button::{ButtonSize, ButtonVariant, ui_button};
use crate::ui::ui_layout::{section_title, ui_card};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use tft_core::match_timeline::{MatchTimeline, PlacedUnit};
use tft_core::match_timeline_summary::{PhaseStats, Streak, summarize_timeline};
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::player_profile::PlayerMatch;

/// "1234" → "1,2k" (damage numbers).
pub(crate) fn compact(n: u32) -> String {
    if n < 1000 { n.to_string() } else { format!("{:.1}k", f64::from(n) / 1000.).replace('.', ",") }
}

impl PlayerScreen {
    pub(crate) fn render_recap(&self, snapshot: &MetaSnapshot, m: &PlayerMatch, t: &MatchTimeline, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let s = summarize_timeline(t);
        let streak = |s: Option<Streak>| match s {
            Some(s) if s.from == s.to => (s.fights.to_string(), format!("Vòng {}", t.rounds[s.from].label)),
            Some(s) => (s.fights.to_string(), format!("Vòng {} → {}", t.rounds[s.from].label, t.rounds[s.to].label)),
            None => ("0".into(), String::new()),
        };
        let ((wins, wins_at), (losses, losses_at)) = (streak(s.win_streak), streak(s.loss_streak));
        let rolls_at = s.rolls_by_level.first().map(|(level, n)| format!("Nhiều nhất: {n} ở cấp {level}")).unwrap_or_default();
        let (gold, gold_at) = match s.richest.map(|i| &t.rounds[i]) {
            Some(r) => (r.gold.unwrap_or(0).to_string(), format!("Vòng {} · còn {} máu", r.label, r.health)),
            None => ("–".into(), String::new()),
        };
        let tiles = h_flex()
            .flex_wrap()
            .gap(px(8.))
            .child(stat_tile("Chuỗi thắng dài nhất", wins, wins_at, cx))
            .child(stat_tile("Chuỗi thua dài nhất", losses, losses_at, cx))
            .child(stat_tile("Số lần roll", s.rolls.to_string(), rolls_at, cx))
            .child(stat_tile("Giữ vàng nhiều nhất", gold, gold_at, cx))
            .child(stat_tile("Thăm dò mỗi vòng", format!("{:.1}s", f64::from(s.scouting_ms) / 1000.).replace('.', ","), "Thời gian xem bàn khác".into(), cx));
        let phases = ui_card(cx)
            .flex_1()
            .min_w(px(340.))
            .child(section_title("Từng giai đoạn", Some("chỉ tính trận gặp người chơi".into()), cx))
            .children(s.phases.iter().enumerate().map(|(i, p)| phase_row(snapshot, i, p, cx)));
        let worst = s.worst_loss.map(|i| {
            let r = &t.rounds[i];
            let board = |label: String, key: &str, units: &[PlacedUnit], cx: &App| {
                v_flex()
                    .gap(px(2.))
                    .child(div().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(label))
                    .child(h_flex().flex_wrap().gap(px(4.)).children(units.iter().enumerate().map(|(s, u)| render_unit(snapshot, &format!("worst-{key}"), s, &u.unit, cx))))
            };
            ui_card(cx)
                .flex_1()
                .min_w(px(340.))
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .child(section_title("Vòng thua nặng nhất", Some(format!("Vòng {} · −{} máu", r.label, r.health_lost()).into()), cx))
                        .child(ui_button("pm-recap-worst", ButtonVariant::Secondary, ButtonSize::Sm, false, false, cx).child("Xem vòng này").on_click(cx.listener(move |this, _, _, cx| this.select_round(i, cx)))),
                )
                .child(board("Bàn của bạn".into(), "me", &r.board, cx))
                .child(board(if r.opponent.is_empty() { "Đối thủ".into() } else { r.opponent_name().to_string() }, "opp", &r.opponent_board, cx))
        });
        let places = self.final_places(&m.match_id);
        v_flex().gap(px(12.)).child(tiles).child(self.render_standings_chart(t, &places, cx)).child(h_flex().flex_wrap().items_start().gap(px(12.)).child(phases).children(worst))
    }
}

/// "Giai đoạn 2 · Thắng 1/5 (20%)" + the champion that carried the damage.
fn phase_row(snapshot: &MetaSnapshot, i: usize, p: &PhaseStats, cx: &App) -> Div {
    let tk = tokens(cx);
    let rate = if p.fights > 0 { (p.wins * 100 + p.fights / 2) / p.fights } else { 0 };
    let color = if p.fights == 0 {
        tk.text_secondary
    } else if rate >= 50 {
        tk.success
    } else {
        tk.danger
    };
    let small = |text: String| div().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(text);
    h_flex()
        .items_center()
        .gap(px(12.))
        .child(
            v_flex()
                .flex_none()
                .w(px(120.))
                .child(div().text_size(px(text_size::caption())).font_weight(FontWeight::SEMIBOLD).child(p.label))
                .child(small(format!("Thắng {}/{} trận", p.wins, p.fights))),
        )
        .child(div().flex_none().w(px(52.)).text_size(px(text_size::headline())).font_weight(FontWeight::BOLD).text_color(color).child(if p.fights > 0 { format!("{rate}%") } else { "–".into() }))
        .children(p.mvp.as_ref().map(|mvp| {
            h_flex()
                .min_w_0()
                .items_center()
                .gap(px(8.))
                .child(game_icon_card(snapshot, IconKind::Champion, &mvp.unit, 34., &format!("pm-mvp-{i}"), cx))
                .child(
                    v_flex()
                        .min_w_0()
                        .child(div().truncate().text_size(px(text_size::caption())).child(format!("{} gánh sát thương", snapshot.unit_name(&mvp.unit))))
                        .child(small(format!("TB {}/trận · cao nhất {}", compact(mvp.average), compact(mvp.best)))),
                )
        }))
}

#[cfg(test)]
mod tests {
    use super::compact;

    #[test]
    fn compact_shortens_thousands() {
        assert_eq!(compact(950), "950");
        assert_eq!(compact(10_615), "10,6k");
    }
}
