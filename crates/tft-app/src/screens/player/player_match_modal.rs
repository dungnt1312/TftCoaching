//! Open match of the "Lịch sử đấu" list, shown as a modal over the page (scrim, centered panel,
//! ✕ / Esc / click outside closes). Layout, top to bottom:
//! - header: placement badge, "Hạng 5 · Xếp hạng" + one meta line (time, length, last round,
//!   level, LP, lobby rank), the icon actions + "Hỏi AI phân tích trận", close;
//! - the final board (traits over units) on a subtle strip;
//! - underline tabs "Người chơi (8)" (default, `player_match_lobby_view`) / "Phân tích", plus
//!   "Tổng kết" / "Dòng thời gian" / "Chi tiết vòng" when the match was recorded by MetaTFT's app;
//! - the scrolling tab body (`render_match_detail`).
//!
//! Frame and header come from `ui::ui_modal`; `AppRoot` mounts it beside the AI chat.

use super::player_match_detail_panel::DetailTab;
use super::player_match_row::render_unit;
use super::player_rank_format::{format_ago, format_duration, localize_rank, lp_in_division, placement_color, queue_label, signed_lp};
use crate::comp_view_parts::trait_count_badge;
use crate::design_tokens::{text_size, tokens};
use crate::screens::player_screen::{LookupState, PlayerScreen};
use crate::ui::ui_badges::ui_mark;
use crate::ui::ui_layout::{underline_tab, underline_tab_strip};
use crate::ui::ui_modal::{MODAL_LEAD, MODAL_PAD_X, ModalSize, modal_close_button, modal_header, modal_layer, modal_panel, modal_subtitle, modal_title};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::metatft_client::now_ms;
use tft_core::player_history_insights::round_label;
use tft_core::player_profile::{PlayerMatch, PlayerProfile};

impl PlayerScreen {
    /// Closes the modal and hands the keyboard back to the match search box (page shortcuts keep working).
    pub(crate) fn close_match(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let open = self.expanded.take().is_some();
        if open {
            let handle = self.match_search.read(cx).focus_handle(cx);
            window.focus(&handle, cx);
            cx.notify();
        }
        open
    }

    /// The modal of the open match for `AppRoot` to mount, `None` when no match is open. The keyboard
    /// moves into it when it opens, and returns to it while `keep_focus` (nobody else, such as the AI
    /// chat, is using it).
    pub(crate) fn render_page_modal(&mut self, keep_focus: bool, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let modal = match (&self.snapshot, &self.state) {
            (Some(snapshot), LookupState::Result(profile, ..)) => self.render_match_modal(&snapshot.clone(), &profile.clone(), cx),
            _ => None,
        };
        if modal.is_none() {
            self.modal_focused_for = None;
        } else if self.modal_focused_for != self.expanded || (keep_focus && !self.modal_focus.contains_focused(window, cx)) {
            self.modal_focused_for = self.expanded.clone();
            window.focus(&self.modal_focus, cx);
        }
        modal
    }

    fn render_match_modal(&self, snapshot: &MetaSnapshot, profile: &PlayerProfile, cx: &mut Context<Self>) -> Option<AnyElement> {
        let open = self.expanded.as_deref()?;
        let m = profile.matches.iter().find(|m| m.match_id == open)?;
        let panel = modal_panel("pm-modal-panel", ModalSize::Large, cx)
            .child(self.render_modal_header(m, cx))
            .child(render_modal_board(snapshot, m, cx))
            .child(self.render_modal_tabs(m, cx))
            .child(div().id("pm-modal-body").flex_1().min_h_0().overflow_y_scrollbar().child(self.render_match_detail(snapshot, m, cx)));
        Some(
            modal_layer("pm-modal-scrim", cx)
                .track_focus(&self.modal_focus)
                // A press inside takes the keyboard back from the chat (the panel stops the bubbling
                // press, so `track_focus` alone never sees it).
                .capture_any_mouse_down(cx.listener(|this, _, window, cx| {
                    if !this.modal_focus.contains_focused(window, cx) {
                        window.focus(&this.modal_focus, cx);
                    }
                }))
                // ← / → step through the rounds of "Chi tiết vòng" (Alt+← stays "back").
                .capture_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                    let forward = match ev.keystroke.key.as_str() {
                        "left" => false,
                        "right" => true,
                        _ => return,
                    };
                    if !ev.keystroke.modifiers.modified() && this.step_round(forward, cx) {
                        cx.stop_propagation();
                    }
                }))
                .on_click(cx.listener(|this, _, window, cx| {
                this.close_match(window, cx);
            }))
                .child(panel)
                .into_any_element(),
        )
    }

    /// Placement badge, title + meta line, actions, close.
    fn render_modal_header(&self, m: &PlayerMatch, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let badge = ui_mark(format!("#{}", m.placement), placement_color(m.placement), MODAL_LEAD, MODAL_LEAD, text_size::title(), cx);
        // "14 giờ trước · 36:46 · Vòng 5-5 · Cấp 10 · Phòng: Bạch Kim I 62 LP".
        let mut meta = vec![format_ago(m.timestamp_ms, now_ms()), format_duration(m.duration_s)];
        if m.last_round > 0 {
            meta.push(format!("Vòng {}", round_label(m.last_round)));
        }
        meta.push(format!("Cấp {}", m.level));
        if !m.lobby_rating.is_empty() {
            meta.push(format!("Phòng: {}", localize_rank(&m.lobby_rating)));
        }
        let meta = meta.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
        let lp = h_flex()
            .items_baseline()
            .gap(px(6.))
            .when_some(m.rating_after, |d, after| d.child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(format!("{} ĐNG", lp_in_division(after)))))
            .when_some(m.lp_delta, |d, delta| {
                d.child(
                    div()
                        .text_size(px(text_size::caption()))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if delta >= 0 { tk.success } else { tk.danger })
                        .child(format!("{} ĐNG", signed_lp(delta))),
                )
            });
        let title = h_flex().flex_wrap().items_baseline().gap_x(px(10.)).child(modal_title(format!("Hạng {} · {}", m.placement, queue_label(m.queue_id)))).child(lp);
        let close = modal_close_button("pm-modal-close", cx).on_click(cx.listener(|this, _, window, cx| {
                this.close_match(window, cx);
            }));
        modal_header(
            Some(badge.into_any_element()),
            title,
            Some(modal_subtitle(meta, cx).into_any_element()),
            Some(self.render_match_header_actions(m, cx).into_any_element()),
            close,
            cx,
        )
    }

    /// "Người chơi (8)" / "Phân tích" + the round tabs of a recorded match.
    fn render_modal_tabs(&self, m: &PlayerMatch, cx: &mut Context<Self>) -> Div {
        const TABS: [(DetailTab, &str); 5] = [
            (DetailTab::Lobby, "Người chơi (8)"),
            (DetailTab::Analysis, "Phân tích"),
            (DetailTab::Recap, "Tổng kết"),
            (DetailTab::Timeline, "Dòng thời gian"),
            (DetailTab::Round, "Chi tiết vòng"),
        ];
        let shown = self.shown_detail_tab(m);
        let tabs = TABS.into_iter().filter(|(tab, _)| !tab.needs_recording() || !m.timeline_url.is_empty()).map(|(tab, label)| {
            underline_tab(SharedString::from(format!("pm-detail-tab-{label}")), label, tab == shown, cx).on_click(cx.listener(move |this, _, _, cx| {
                this.detail_tab = tab;
                cx.notify();
            }))
        });
        underline_tab_strip(cx).px(px(MODAL_PAD_X - 16.)).children(tabs)
    }
}

/// The player's final board: active traits over the units (stars, champion, items).
fn render_modal_board(snapshot: &MetaSnapshot, m: &PlayerMatch, cx: &App) -> Div {
    let tk = tokens(cx);
    v_flex()
        .flex_none()
        .gap(px(6.))
        .px(px(MODAL_PAD_X))
        .py(px(10.))
        .bg(tk.surface_subtle)
        .child(h_flex().flex_wrap().gap(px(4.)).children(m.traits.iter().map(|(id, tier)| trait_count_badge(snapshot, id, *tier, cx))))
        .child(h_flex().flex_wrap().gap(px(6.)).children(m.units.iter().enumerate().map(|(i, u)| render_unit(snapshot, &format!("modal-{}", m.match_id), i, u, cx))))
}
