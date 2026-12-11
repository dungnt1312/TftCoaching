//! "Người chơi (8)" tab of the match modal, laid out like MetaTFT's "Players" tab: a lobby summary
//! line (average opponent rank, patch, game length), then one row per player — placement, level
//! badge, name (click = look that player up on the match's server) with rank emblem + rank,
//! elimination time · round (+ gold left, kills), board value with a bar scaled to the lobby's
//! strongest board, and the final board (every active trait over the units). The looked-up player's
//! row is highlighted.

use super::player_match_row::{level_badge, render_unit};
use super::player_profile_card::dng_label;
use super::player_rank_emblem_view::rank_emblem;
use super::player_rank_format::{format_duration, localize_rank, medal_color, placement_color};
use crate::comp_view_parts::trait_count_badge;
use crate::design_tokens::{radius, text_size, tokens};
use crate::screens::player_screen::PlayerScreen;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::match_analysis::MatchAnalysis;
use tft_core::match_detail::{LobbyPlayer, MatchDetail};
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::player_history_insights::round_label;
use tft_core::player_profile::PlayerMatch;
use tft_core::rank_emblem_cache::EmblemSize;

const PLACE_W: f32 = 26.;
const PLAYER_W: f32 = 196.;
const VALUE_W: f32 = 78.;

impl PlayerScreen {
    /// `m` = the looked-up player's history entry of this match (for the lobby's average rank).
    pub(crate) fn render_lobby(&self, snapshot: &MetaSnapshot, m: &PlayerMatch, detail: &MatchDetail, analysis: Option<&MatchAnalysis>, cx: &mut Context<Self>) -> Div {
        let me = analysis.map(|a| a.me);
        // Board values come from the analysis (one row per lobby player, same order).
        let values: Vec<Option<(u32, u8)>> = (0..detail.players.len()).map(|i| analysis.and_then(|a| a.rows.get(i)).map(|r| (r.board_value, r.board_rank))).collect();
        let max_value = values.iter().flatten().map(|(v, _)| *v).max().unwrap_or(0).max(1);
        let rows = detail
            .players
            .iter()
            .enumerate()
            .map(|(i, p)| self.render_lobby_row(snapshot, detail, i, p, me == Some(i), values[i], max_value, cx))
            .collect::<Vec<_>>();
        v_flex().gap(px(10.)).child(lobby_summary(m, detail, cx)).child(v_flex().gap(px(6.)).children(rows))
    }

    #[allow(clippy::too_many_arguments)]
    fn render_lobby_row(
        &self,
        snapshot: &MetaSnapshot,
        detail: &MatchDetail,
        i: usize,
        p: &LobbyPlayer,
        is_me: bool,
        value: Option<(u32, u8)>,
        max_value: u32,
        cx: &mut Context<Self>,
    ) -> Div {
        let tk = tokens(cx);
        let riot_id = p.riot_id.clone();
        // Look the name up on the match's own server, not the selected region chip.
        let platform = detail.platform().to_string();
        let (name, tag) = p.riot_id.rsplit_once('#').map(|(n, t)| (n.to_string(), format!("#{t}"))).unwrap_or((p.riot_id.clone(), String::new()));
        let name = h_flex()
            .id(SharedString::from(format!("lobby-name-{i}")))
            .min_w_0()
            .items_baseline()
            .gap(px(1.))
            .text_size(px(text_size::caption()))
            .when(!riot_id.is_empty(), |d| d.cursor_pointer().hover(|s| s.text_color(tk.accent_text)))
            .child(div().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).child(if p.riot_id.is_empty() { "(ẩn danh)".to_string() } else { name }))
            .child(div().flex_none().text_size(px(text_size::micro())).text_color(tk.text_tertiary).child(tag))
            .on_click(cx.listener(move |this, _, window, cx| {
                if !riot_id.is_empty() {
                    this.open_player(&riot_id, &platform, window, cx);
                }
            }));
        let rank = (!p.rank_text.is_empty()).then(|| {
            h_flex()
                .min_w_0()
                .items_center()
                .gap(px(4.))
                .child(rank_emblem(&p.rank_text, EmblemSize::Small, 16., cx))
                .child(div().min_w_0().truncate().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(dng_label(&localize_rank(&p.rank_text))))
        });
        // "31:41 · 6-1 · 3 vàng · hạ 2": when and where the player went out, leftovers, kills.
        let mut out = vec![format_duration(p.time_eliminated_s), round_label(p.last_round)];
        if p.gold_left > 0 {
            out.push(format!("{} vàng", p.gold_left));
        }
        if p.players_eliminated > 0 {
            out.push(format!("hạ {}", p.players_eliminated));
        }
        let out = out.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
        let player = h_flex()
            .flex_none()
            .w(px(PLAYER_W))
            .items_center()
            .gap(px(8.))
            .child(level_badge(p.level, cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(1.))
                    .child(name)
                    .children(rank)
                    .child(div().truncate().text_size(px(text_size::micro())).text_color(tk.text_tertiary).child(out)),
            );
        let board = v_flex()
            .flex_1()
            .min_w_0()
            .gap(px(4.))
            .child(h_flex().flex_wrap().gap(px(4.)).children(p.traits.iter().map(|t| trait_count_badge(snapshot, &t.id, t.tier_current, cx))))
            .child(h_flex().flex_wrap().gap(px(4.)).children(p.units.iter().enumerate().map(|(s, u)| render_unit(snapshot, &format!("lobby{i}"), s, u, cx))));
        h_flex()
            .items_center()
            .gap(px(12.))
            .px(px(12.))
            .py(px(8.))
            .rounded(px(radius::MD))
            .border_1()
            .border_color(if is_me { tk.accent_text } else { tk.border })
            .bg(if is_me { tk.selected } else { tk.surface })
            .child(
                div()
                    .flex_none()
                    .w(px(PLACE_W))
                    .text_size(px(text_size::scaled(20.)))
                    .font_weight(FontWeight::BOLD)
                    .text_color(placement_color(p.placement))
                    .child(p.placement.to_string()),
            )
            .child(player)
            .children(value.map(|(v, rank)| board_value(i, v, rank, max_value, cx)))
            .child(board)
    }
}

/// Average opponent rank of the lobby (MetaTFT's "Avg Opponent Rank"), patch and game length.
fn lobby_summary(m: &PlayerMatch, detail: &MatchDetail, cx: &App) -> Div {
    let tk = tokens(cx);
    let label = |text: &str| div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(text.to_string());
    let value = |text: String| div().text_size(px(text_size::caption())).font_weight(FontWeight::SEMIBOLD).child(text);
    h_flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(20.))
        .gap_y(px(6.))
        .when(!m.lobby_rating.is_empty(), |d| {
            d.child(
                h_flex()
                    .items_center()
                    .gap(px(6.))
                    .child(label("Rank TB đối thủ"))
                    .child(rank_emblem(&m.lobby_rating, EmblemSize::Small, 18., cx))
                    .child(value(dng_label(&localize_rank(&m.lobby_rating)))),
            )
        })
        .when(!detail.patch.is_empty(), |d| d.child(h_flex().gap(px(6.)).child(label("Bản")).child(value(detail.patch.clone()))))
        .when(detail.game_length_s > 0, |d| d.child(h_flex().gap(px(6.)).child(label("Thời lượng")).child(value(format_duration(detail.game_length_s)))))
}

/// MetaTFT's "Board Value": the number, its rank in the lobby and a bar relative to the strongest board.
fn board_value(i: usize, value: u32, rank: u8, max_value: u32, cx: &App) -> Stateful<Div> {
    let tk = tokens(cx);
    let share = value as f32 / max_value as f32;
    v_flex()
        .id(SharedString::from(format!("lobby-value-{i}")))
        .flex_none()
        .w(px(VALUE_W))
        .gap(px(3.))
        .child(
            h_flex()
                .items_baseline()
                .gap(px(4.))
                .child(div().text_size(px(text_size::caption())).font_weight(FontWeight::BOLD).child(value.to_string()))
                .child(div().text_size(px(text_size::micro())).text_color(tk.text_tertiary).child(format!("#{rank}"))),
        )
        .child(div().h(px(4.)).w_full().rounded(px(2.)).bg(tk.track).child(div().h_full().rounded(px(2.)).bg(medal_color(rank)).w(relative(share.clamp(0.04, 1.)))))
        .tooltip(move |window, cx| Tooltip::new(format!("Sức mạnh đội hình: {value} (thứ {rank} trong phòng) · tổng giá tướng trên bàn, mỗi sao ×3")).build(window, cx))
}
