//! One match of the "Lịch sử đấu" list (MetaTFT layout, framed like the comps rows): placement
//! bar + number, queue, time, length · last round; level badge over LP after + change; active
//! traits above the final board (stars, champion, items with hover cards); actions + chevron.

use super::player_rank_format::{format_ago, format_duration, localize_rank, lp_in_division, placement_color, queue_label, signed_lp};
use super::player_trait_tier_badge::{sorted_trait_order, trait_tier_badge};
use crate::design_tokens::{text_size, tokens};
use crate::game_icons::{IconKind, game_icon_card};
use crate::ui::ui_button::button_icon;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::match_analysis::board_value;
use tft_core::player_history_insights::round_label;
use tft_core::player_profile::{MatchUnit, PlayerMatch};
use tft_core::profile_icon_cache::tactician_file;

/// Board value drawn as a full bar (a strong late-game board; higher values cap the bar).
const FULL_BOARD_VALUE: f32 = 160.;
const MAX_ITEM_ICONS: usize = 3;
const ITEM_ICON_PX: f32 = 16.;
const UNIT_ICON_PX: f32 = 32.;

/// Id of a match row: Riot match id, else its timestamp.
fn row_key(m: &PlayerMatch) -> String {
    if m.match_id.is_empty() { format!("t{}", m.timestamp_ms) } else { m.match_id.clone() }
}

/// Width of the first column (placement + queue, time, length · stage).
const SUMMARY_W: f32 = 112.;
/// Width of the level + LP column.
const LP_W: f32 = 72.;
/// Width of the board value column.
const VALUE_W: f32 = 56.;

/// Clickable content of a match row (no frame; `match_row_frame` adds it): placement + queue, time
/// ago and length · stage; level badge over LP after + change; active traits over the final board;
/// then `trailing` (row actions) and the "open" chevron (hidden when `expanded`: the row is the
/// match modal's header). Lobby rank is the first column's tooltip.
pub(crate) fn render_match_row(snapshot: &MetaSnapshot, m: &PlayerMatch, now_ms: u64, expanded: bool, trailing: AnyElement, cx: &App) -> Stateful<Div> {
    let tk = tokens(cx);
    // Stable element key: hover / tooltip state follows the match when the list is filtered.
    let key = row_key(m);
    let meta = |text: String| div().whitespace_nowrap().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(text);
    // "34:03 · 6-1": game length and the stage the player was knocked out in.
    let length = [format_duration(m.duration_s), if m.last_round > 0 { round_label(m.last_round) } else { String::new() }];
    let length = length.iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" · ");
    let lobby: Option<SharedString> = (!m.lobby_rating.is_empty()).then(|| format!("Phòng: {}", localize_rank(&m.lobby_rating)).into());
    let summary = v_flex()
        .id(SharedString::from(format!("pm-sum-{key}")))
        .flex_none()
        .w(px(SUMMARY_W))
        .gap(px(1.))
        .child(
            h_flex()
                .items_baseline()
                .gap(px(6.))
                .child(
                    div()
                        .text_size(px(text_size::scaled(22.)))
                        .line_height(px(text_size::scaled(26.)))
                        .font_weight(FontWeight::BOLD)
                        .text_color(placement_color(m.placement))
                        .child(format!("#{}", m.placement)),
                )
                .child(div().whitespace_nowrap().text_size(px(text_size::caption())).font_weight(FontWeight::SEMIBOLD).child(queue_label(m.queue_id))),
        )
        .child(meta(format_ago(m.timestamp_ms, now_ms)))
        .when(!length.is_empty(), |d| d.child(meta(length)))
        .when_some(lobby, |d, text| d.tooltip(move |window, cx| Tooltip::new(text.clone()).build(window, cx)));
    let lp = v_flex()
        .flex_none()
        .w(px(LP_W))
        .items_center()
        .gap(px(2.))
        // Room for the level badge hanging under the portrait.
        .child(div().mb(px(6.)).child(tactician_portrait(m, cx)))
        .when_some(m.rating_after, |d, after| d.child(meta(format!("{} ĐNG", lp_in_division(after)))))
        .when_some(m.lp_delta, |d, delta| {
            d.child(
                div()
                    .whitespace_nowrap()
                    .text_size(px(text_size::micro()))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if delta >= 0 { tk.success } else { tk.danger })
                    .child(format!("{} ĐNG", signed_lp(delta))),
            )
        });
    let board = v_flex()
        .flex_1()
        .min_w_0()
        .gap(px(4.))
        .child(h_flex().flex_wrap().gap(px(4.)).children(sorted_trait_order(snapshot, &m.traits).into_iter().map(|i| trait_tier_badge(snapshot, &m.traits[i].0, m.traits[i].1, cx))))
        .child(h_flex().flex_wrap().gap(px(4.)).children(m.units.iter().enumerate().map(|(i, u)| render_unit(snapshot, &key, i, u, cx))));
    let chevron = div()
        .flex_none()
        .w(px(16.))
        .text_color(tk.text_secondary)
        // "›" = opens the match modal; hidden on the modal's own header row (`expanded`).
        .when(!m.detail_url.is_empty() && !expanded, |d| d.child(button_icon("chevron-right", 14.)));
    h_flex()
        .id(SharedString::from(format!("player-match-{key}")))
        .items_center()
        .gap(px(14.))
        .px(px(12.))
        .py(px(8.))
        .cursor_pointer()
        .hover(|s| s.bg(tk.hover))
        .child(summary)
        .child(lp)
        .child(board_value_cell(snapshot, m, &key, cx))
        .child(board)
        .child(h_flex().flex_none().items_center().gap(px(2.)).child(trailing).child(chevron))
}

/// Frame of one match (same look as the comps list rows): 4px placement-coloured bar on the left,
/// neutral 1px border (accent while open), the row and, when open, its detail panel below.
pub(crate) fn match_row_frame(placement: u8, expanded: bool, row: Stateful<Div>, detail: Option<AnyElement>, cx: &App) -> Div {
    let tk = tokens(cx);
    h_flex()
        .flex_none()
        .items_stretch()
        .overflow_hidden()
        // Square, and no left border: the placement bar is the left edge.
        .border_1()
        .border_l_0()
        .border_color(if expanded { tk.accent_text } else { tk.border })
        .bg(tk.surface)
        .child(div().flex_none().w(px(4.)).bg(placement_color(placement)))
        .child(v_flex().flex_1().min_w_0().child(row).children(detail))
}

/// MetaTFT's board value column: gold value of the final board (cost × copies, no items) over a
/// short bar in the placement colour; the tooltip explains the number.
fn board_value_cell(snapshot: &MetaSnapshot, m: &PlayerMatch, key: &str, cx: &App) -> Stateful<Div> {
    let tk = tokens(cx);
    let value = board_value(&m.units, snapshot);
    let share = (value as f32 / FULL_BOARD_VALUE).clamp(0.04, 1.);
    let tip: SharedString = format!("Sức mạnh đội hình: {value} vàng (tổng giá tướng trên bàn, mỗi sao ×3, không tính trang bị)").into();
    v_flex()
        .id(SharedString::from(format!("pm-value-{key}")))
        .flex_none()
        .w(px(VALUE_W))
        .gap(px(4.))
        .child(
            h_flex()
                .gap(px(5.))
                .items_center()
                .child(div().size(px(10.)).rounded_full().bg(rgb(0xd4a440)).border_1().border_color(rgb(0x8a6a20)))
                .child(div().text_size(px(text_size::caption())).font_weight(FontWeight::SEMIBOLD).child(value.to_string())),
        )
        .child(div().h(px(4.)).w_full().rounded(px(2.)).bg(tk.fill_secondary).child(div().h_full().w(relative(share)).rounded(px(2.)).bg(placement_color(m.placement))))
        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
}

/// Round badge with the player's final level (match rows, lobby rows).
pub(crate) fn level_badge(level: u8, cx: &App) -> Div {
    let tk = tokens(cx);
    div()
        .flex()
        .flex_none()
        .size(px(28.))
        .items_center()
        .justify_center()
        .rounded(px(28.))
        .border_2()
        .border_color(tk.border_strong)
        .bg(tk.fill_secondary)
        .text_size(px(text_size::caption()))
        .font_weight(FontWeight::BOLD)
        .child(level.to_string())
}

/// Size of the tactician portrait in the match rows.
const TACTICIAN_PX: f32 = 44.;

/// MetaTFT's "PlayerMatchTactician": the little legend portrait (round, placement-coloured ring)
/// with the final level in a small badge at its bottom; just the level badge until the picture
/// is downloaded (or when the match has none).
fn tactician_portrait(m: &PlayerMatch, cx: &App) -> Div {
    let tk = tokens(cx);
    let Some(path) = tactician_file(&m.tactician) else { return level_badge(m.level, cx) };
    div()
        .relative()
        .flex_none()
        .size(px(TACTICIAN_PX))
        .child(
            div()
                .size_full()
                .rounded_full()
                .overflow_hidden()
                .border_2()
                .border_color(placement_color(m.placement))
                .bg(tk.fill_secondary)
                .child(img(path).size_full().rounded_full().object_fit(ObjectFit::Cover)),
        )
        .child(
            div()
                .absolute()
                .bottom(px(-6.))
                .left(px((TACTICIAN_PX - 20.) / 2.))
                .flex()
                .size(px(20.))
                .items_center()
                .justify_center()
                .rounded_full()
                .border_1()
                .border_color(tk.border_strong)
                .bg(tk.surface)
                .text_size(px(text_size::micro()))
                .font_weight(FontWeight::BOLD)
                .child(m.level.to_string()),
        )
}

/// One board unit: stars above, champion icon, up to 3 tiny item icons below.
pub(crate) fn render_unit(snapshot: &MetaSnapshot, match_key: &str, slot: usize, unit: &MatchUnit, cx: &App) -> Div {
    let tk = tokens(cx);
    let scope = format!("pm-{match_key}-{slot}");
    let star_color: Hsla = rgb(if unit.stars >= 3 { 0xf0c040 } else { 0x9aa4ad }).into();
    v_flex()
        .items_center()
        .child(div().h(px(12.)).text_size(px(9.)).line_height(px(12.)).text_color(star_color).child("★".repeat(unit.stars.clamp(0, 5) as usize)))
        .child(game_icon_card(snapshot, IconKind::Champion, &unit.id, UNIT_ICON_PX, &scope, cx))
        .child(
            h_flex()
                .h(px(ITEM_ICON_PX))
                .gap(px(1.))
                .text_color(tk.text_secondary)
                .children(unit.items.iter().take(MAX_ITEM_ICONS).enumerate().map(|(i, item)| game_icon_card(snapshot, IconKind::Item, item, ITEM_ICON_PX, &format!("{scope}-{i}"), cx))),
        )
}
