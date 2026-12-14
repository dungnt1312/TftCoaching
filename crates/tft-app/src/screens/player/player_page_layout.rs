//! Page layout of the "Lịch sử đấu" screen, following MetaTFT's player page: the search bar, the
//! queue tabs, then the overview row — profile card next to the top card ("20 Trận Gần Nhất" | LP
//! chart) — and below it, across the whole page, the section tabs (matches / stats / insight) with
//! their trailing controls and the active section's content.

use super::super::{LookupState, MatchWindow, PAGE, PlayerScreen, PlayerTab, TABS};
use super::player_history_insights_view::render_history_insights;
use super::player_match_row::{match_row_frame, render_match_row};
use super::player_overview_cards::{SEASONS_SHOWN, SeasonLayout, render_placement_chart, render_season_ranks, render_stat_tiles};
use super::player_profile_card::{LEFT_COLUMN_W, render_profile_card};
use super::player_top_picks::render_top_picks;
use crate::comp_view_parts::search_box;
use crate::design_tokens::{text_size, tokens};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, button_icon, ui_button};
use crate::ui::ui_layout::{toggle_button, ui_card, underline_tab, underline_tab_strip};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::rc::Rc;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::metatft_client::now_ms;
use tft_core::player_history_insights::HistoryInsights;
use tft_core::player_profile::PlayerProfile;
use tft_core::player_profile_insights::{PlayerInsights, QueueFilter, filter_matches};
use tft_core::player_style_tags::STYLE_GAMES;

use super::super::QUEUES;
use super::player_lp_trend_card::LP_CHART_MIN_W;
use super::player_recent_matches_card::RECENT_BLOCK_W;
use super::player_region_picker::SEARCH_ROW_H;

/// Smallest width of the right column before the page scrolls sideways instead.
const RIGHT_COLUMN_MIN_W: f32 = 560.;
const COLUMN_GAP: f32 = 12.;
/// Padding + border of a `ui_card`, both sides.
const CARD_INSET: f32 = 30.;
/// Narrowest page where the LP chart fits beside "20 Trận Gần Nhất". From there on the top card is
/// short, so "Lịch Sử ĐNG" moves from the profile card to a strip under it: both columns then end
/// at about the same height and leave no hole above the full-width tabs.
const WIDE_PAGE_W: f32 = LEFT_COLUMN_W + COLUMN_GAP + CARD_INSET + RECENT_BLOCK_W + TOP_CARD_GAP + LP_CHART_MIN_W;
const TOP_CARD_GAP: f32 = 24.;
const SEASON_TILE_MIN_W: f32 = 222.;
const SEASON_TILE_GAP: f32 = 8.;

impl PlayerScreen {
    /// MetaTFT's search row: region picker ("VN ▾"), the Riot ID box (✕ + dropdown), "Tìm Kiếm"
    /// (empty box = the owner's own account), then the follow toggle of the profile on screen.
    pub(crate) fn render_top_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let loading = matches!(self.state, LookupState::Loading);
        let follow_toggle = self.render_follow_toggle(cx);
        let picker = self.render_region_picker(cx);
        let search_box = self.render_search_box(cx);
        h_flex()
            .flex_none()
            .gap(px(8.))
            .items_center()
            .child(picker)
            .child(search_box)
            .child(
                ui_button("player-search", ButtonVariant::Secondary, ButtonSize::Md, false, loading, cx)
                    .h(px(SEARCH_ROW_H))
                    .child(button_icon("search", 15.))
                    .child("Tìm Kiếm")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.history.open = false;
                        this.search(true, cx);
                    })),
            )
            .children(follow_toggle)
    }

    /// Queue tabs above the columns (MetaTFT's "All Queues / Normal / Ranked"): every number on the
    /// page follows the chosen queue.
    fn render_queue_tabs(&self, cx: &mut Context<Self>) -> Div {
        underline_tab_strip(cx).children(QUEUES.iter().map(|&(queue, label)| {
            let label = if queue == QueueFilter::All { "Tất cả chế độ" } else { label };
            underline_tab(SharedString::from(format!("player-queue-{label}")), label, queue == self.queue, cx).on_click(cx.listener(move |this, _, _, cx| {
                this.queue = queue;
                this.shown = PAGE;
                this.refresh_insights();
                cx.notify();
            }))
        }))
    }

    /// Match-window toggles ("20 trận" / "50 trận" / "Cả mùa") of the stats and insight tabs.
    fn render_window_chips(&self, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let chips = MatchWindow::ALL.iter().map(|&w| {
            toggle_button(SharedString::from(format!("player-window-{}", w.label())), w.label(), w == self.window, false, cx).on_click(cx.listener(move |this, _, _, cx| {
                this.window = w;
                this.refresh_insights();
                cx.notify();
            }))
        });
        h_flex()
            .items_center()
            .gap(px(6.))
            .child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child("Phạm vi"))
            .children(chips)
    }

    /// Section tabs on the left of the strip; the match search box (matches tab) or the window
    /// toggles on the right.
    fn render_tab_bar(&self, cx: &mut Context<Self>) -> Div {
        let tabs = TABS.iter().map(|&(tab, label)| {
            underline_tab(SharedString::from(format!("player-tab-{label}")), label, tab == self.tab, cx).on_click(cx.listener(move |this, _, _, cx| {
                this.tab = tab;
                cx.notify();
            }))
        })
        .collect::<Vec<_>>();
        let right = match self.tab {
            PlayerTab::History => search_box(&self.match_search, Some(260.), cx).into_any_element(),
            _ => self.render_window_chips(cx).into_any_element(),
        };
        underline_tab_strip(cx).justify_between().gap_x(px(8.)).child(h_flex().children(tabs)).child(div().pb(px(6.)).child(right))
    }

    pub(crate) fn render_result(&self, snapshot: &MetaSnapshot, profile: &Rc<PlayerProfile>, ins: &PlayerInsights, history: &HistoryInsights, cx: &mut Context<Self>) -> AnyElement {
        let matches = filter_matches(&profile.matches, self.queue, self.window.limit());
        let recent = filter_matches(&profile.matches, self.queue, Some(STYLE_GAMES));
        let style = self.view_cache.borrow_mut().style(profile, self.queue, snapshot);
        let all_of_queue = filter_matches(&profile.matches, self.queue, None);
        let queue_note = QUEUES.iter().find(|(q, _)| *q == self.queue).map(|(_, l)| if self.queue == QueueFilter::All { "Tất cả chế độ" } else { *l }).unwrap_or("");
        // The whole ranked set is known exactly from MetaTFT's season stats (not capped by history).
        let season_ranked = self.queue == QueueFilter::Ranked && self.window == MatchWindow::Season && profile.ranked_placements.iter().sum::<u32>() > 0;
        let (placements, placement_games) =
            if season_ranked { (profile.ranked_placements, profile.ranked_placements.iter().sum::<u32>() as usize) } else { (ins.placements, ins.games) };
        let top_card = ui_card(cx)
            .flex_row()
            .flex_wrap()
            .items_start()
            .gap(px(TOP_CARD_GAP))
            .child(self.render_recent_matches(&recent, &style, cx))
            .child(self.render_lp_trend(profile, cx));
        let content = match self.tab {
            PlayerTab::History => self.render_history_list(snapshot, profile, cx),
            PlayerTab::Overview => v_flex()
                .gap(px(12.))
                .child(render_stat_tiles(ins, cx))
                .child(render_placement_chart(format!("Phân bố hạng ({placement_games} trận)"), placements, cx))
                .child(render_top_picks(self, snapshot, ins, cx))
                .into_any_element(),
            PlayerTab::Insights => render_history_insights(self, snapshot, history, &matches, cx).into_any_element(),
        };
        let current_set = snapshot.set_name.trim_start_matches(|c: char| !c.is_ascii_digit()).to_string();
        // Width measured last frame (window, sidebar and chat panel all change it).
        let page_w = self.page_width.get();
        let wide = page_w >= WIDE_PAGE_W;
        let season_layout = if wide {
            // Exactly one full line of tiles until "Xem thêm".
            let space = page_w - LEFT_COLUMN_W - COLUMN_GAP - CARD_INSET;
            let per_line = (((space + SEASON_TILE_GAP) / (SEASON_TILE_MIN_W + SEASON_TILE_GAP)) as usize).max(SEASONS_SHOWN);
            SeasonLayout { shown: per_line, tile_w: Some(((space + SEASON_TILE_GAP) / per_line as f32 - SEASON_TILE_GAP).floor()) }
        } else {
            SeasonLayout { shown: SEASONS_SHOWN, tile_w: None }
        };
        let seasons = render_season_ranks(profile, &current_set, self.show_all_seasons, season_layout, cx.listener(|this, _, _, cx| {
            this.show_all_seasons = !this.show_all_seasons;
            cx.notify();
        }), cx);
        let (left_seasons, right_seasons) = if wide { (None, seasons) } else { (seasons, None) };
        // Both columns stretch to the taller one, so their cards end on the same line.
        let left = v_flex().flex_none().w(px(LEFT_COLUMN_W)).child(render_profile_card(profile, &all_of_queue, queue_note, &style, left_seasons, cx).flex_grow(1.));
        let right = v_flex()
            .flex_1()
            .min_w(px(RIGHT_COLUMN_MIN_W))
            .gap(px(12.))
            .child(top_card.flex_grow(1.))
            .children(right_seasons.map(|s| ui_card(cx).child(s)));
        v_flex()
            .relative()
            .gap(px(12.))
            .pb(px(16.))
            .child(self.width_tracker())
            .child(self.render_queue_tabs(cx))
            .child(h_flex().items_stretch().gap(px(COLUMN_GAP)).child(left).child(right))
            .child(self.render_tab_bar(cx))
            .child(content)
            .into_any_element()
    }

    /// Invisible layer that records the page width for the next frame (redraws when it changed).
    fn width_tracker(&self) -> impl IntoElement + use<> {
        let measured = self.page_width.clone();
        canvas(
            move |bounds, window, _| {
                let w = f32::from(bounds.size.width);
                if (w - measured.get()).abs() > 1. {
                    measured.set(w);
                    window.refresh();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
    }

    /// Paged match list (filtered by queue + search text); clicking a match opens its lobby /
    /// analysis in a modal (`player_match_modal`), the row only keeps an accent border.
    fn render_history_list(&self, snapshot: &MetaSnapshot, profile: &Rc<PlayerProfile>, cx: &mut Context<Self>) -> AnyElement {
        let tk = tokens(cx);
        let now = now_ms();
        // Indices of the queue filter + search text matches (cached until one of them changes).
        let rows = self.view_cache.borrow_mut().rows(profile, self.queue, &self.match_query, snapshot);
        let more = rows.len().saturating_sub(self.shown);
        let mut list = v_flex().gap(px(8.));
        if rows.is_empty() {
            list = list.child(div().p(px(12.)).text_color(tk.text_secondary).child("Không có trận nào cho bộ lọc này."));
        }
        for &idx in rows.iter().take(self.shown) {
            let m = &profile.matches[idx];
            let expanded = !m.match_id.is_empty() && self.expanded.as_deref() == Some(m.match_id.as_str());
            let owned = m.clone();
            let copy_icon = self.render_row_copy_icon(m, cx).into_any_element();
            let row = render_match_row(snapshot, m, now, expanded, copy_icon, cx).on_click(cx.listener(move |this, _, _, cx| this.toggle_match(&owned, cx)));
            list = list.child(match_row_frame(m.placement, expanded, row, None, cx));
        }
        list.when(more > 0, |d| {
            d.child(
                ui_button("player-more", ButtonVariant::Secondary, ButtonSize::Md, false, false, cx)
                    .child(button_icon("chevron-down", 15.))
                    .child(format!("Xem thêm {} trận (còn {more})", more.min(PAGE)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.shown += PAGE;
                        cx.notify();
                    })),
            )
        })
        .into_any_element()
    }
}
