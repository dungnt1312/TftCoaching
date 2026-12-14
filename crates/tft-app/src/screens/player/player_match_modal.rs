//! Open match of the "Lịch sử đấu" list, shown as a modal over the page (scrim, centered panel,
//! ✕ / Esc / click outside closes). Layout, top to bottom:
//! - header: placement badge, "Hạng 5 · Xếp hạng" + one meta line (time, length, last round,
//!   level, LP, lobby rank), the icon actions + "Hỏi AI phân tích trận", close;
//! - the final board (traits over units) on a subtle strip;
//! - underline tabs "Người chơi (8)" (default, `player_match_lobby_view`) / "Phân tích", plus
//!   "Tổng kết" / "Dòng thời gian" / "Chi tiết vòng" when the match was recorded by MetaTFT's app;
//! - the scrolling tab body (`render_match_detail`).
//!
//! The panel is as tall as its content, up to 90% of the page.

use super::player_match_detail_panel::DetailTab;
use super::player_match_row::render_unit;
use super::player_rank_format::{format_ago, format_duration, localize_rank, lp_in_division, placement_color, queue_label, signed_lp};
use crate::comp_view_parts::trait_count_badge;
use crate::design_tokens::{radius, text_size, tokens};
use crate::screens::player_screen::PlayerScreen;
use crate::ui::ui_button::{ButtonSize, IconButtonVariant, ui_icon_button};
use crate::ui::ui_layout::{underline_tab, underline_tab_strip};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::metatft_client::now_ms;
use tft_core::player_history_insights::round_label;
use tft_core::player_profile::{PlayerMatch, PlayerProfile};

/// Widest the panel gets (the lobby tab shows 8 boards one per line).
const PANEL_MAX_W: f32 = 1080.;
const BADGE_PX: f32 = 44.;
const HEADER_PX: f32 = 20.;

impl PlayerScreen {
    /// Closes the modal and hands the keyboard back to the match search box (page shortcuts keep working).
    pub(crate) fn close_match(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.expanded.take().is_some() {
            let handle = self.match_search.read(cx).focus_handle(cx);
            window.focus(&handle, cx);
            cx.notify();
        }
    }

    /// The modal of the open match, `None` when no match is open (or it left the profile).
    pub(crate) fn render_match_modal(&self, snapshot: &MetaSnapshot, profile: &PlayerProfile, cx: &mut Context<Self>) -> Option<AnyElement> {
        let open = self.expanded.as_deref()?;
        let m = profile.matches.iter().find(|m| m.match_id == open)?;
        let tk = tokens(cx);
        let panel = v_flex()
            .id("pm-modal-panel")
            .w(relative(0.94))
            .max_w(px(PANEL_MAX_W))
            .max_h(relative(0.9))
            .overflow_hidden()
            .rounded(px(radius::LG))
            .border_1()
            .border_color(tk.border_strong)
            .bg(tk.surface_raised)
            .shadow_lg()
            // Presses inside the panel must not reach the scrim (which closes the modal).
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(self.render_modal_header(m, cx))
            .child(render_modal_board(snapshot, m, cx))
            .child(self.render_modal_tabs(m, cx))
            .child(div().id("pm-modal-body").flex_shrink_1().min_h_0().overflow_y_scrollbar().child(self.render_match_detail(snapshot, m, cx)));
        Some(
            div()
                .id("pm-modal-scrim")
                .track_focus(&self.modal_focus)
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(tk.scrim)
                // Blocks hover / wheel to the page below: without it the page's scroller still
                // counts as hovered and takes the wheel instead of the modal body.
                .occlude()
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| this.close_match(window, cx)))
                .child(panel)
                .into_any_element(),
        )
    }

    /// Placement badge, title + meta line, actions, close.
    fn render_modal_header(&self, m: &PlayerMatch, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let badge = div()
            .flex()
            .flex_none()
            .size(px(BADGE_PX))
            .items_center()
            .justify_center()
            .rounded(px(radius::MD))
            .bg(placement_color(m.placement))
            .text_color(tk.white)
            .text_size(px(text_size::scaled(HEADER_PX)))
            .font_weight(FontWeight::BOLD)
            .child(format!("#{}", m.placement));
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
        let title = v_flex()
            .flex_1()
            .min_w_0()
            .gap(px(3.))
            .child(
                h_flex()
                    .items_baseline()
                    .gap(px(10.))
                    .child(div().text_size(px(text_size::scaled(HEADER_PX - 2.))).font_weight(FontWeight::BOLD).child(format!("Hạng {} · {}", m.placement, queue_label(m.queue_id))))
                    .child(lp),
            )
            .child(div().truncate().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(meta));
        let close = ui_icon_button("pm-modal-close", "close", IconButtonVariant::Ghost, ButtonSize::Md, false, false, cx)
            .tooltip(|window, cx| Tooltip::new("Đóng (Esc)").build(window, cx))
            .on_click(cx.listener(|this, _, window, cx| this.close_match(window, cx)));
        h_flex()
            .flex_none()
            .items_center()
            .gap(px(14.))
            .px(px(16.))
            .py(px(14.))
            .child(badge)
            .child(title)
            .child(self.render_match_header_actions(m, cx))
            .child(close)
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
        underline_tab_strip(cx).px(px(8.)).children(tabs)
    }
}

/// The player's final board: active traits over the units (stars, champion, items).
fn render_modal_board(snapshot: &MetaSnapshot, m: &PlayerMatch, cx: &App) -> Div {
    let tk = tokens(cx);
    v_flex()
        .flex_none()
        .gap(px(6.))
        .px(px(16.))
        .py(px(10.))
        .border_t_1()
        .border_color(tk.divider)
        .bg(tk.surface_subtle)
        .child(h_flex().flex_wrap().gap(px(4.)).children(m.traits.iter().map(|(id, tier)| trait_count_badge(snapshot, id, *tier, cx))))
        .child(h_flex().flex_wrap().gap(px(6.)).children(m.units.iter().enumerate().map(|(i, u)| render_unit(snapshot, &format!("modal-{}", m.match_id), i, u, cx))))
}
