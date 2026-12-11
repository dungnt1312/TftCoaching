//! Riot ID search box of the "Lịch sử đấu" page, laid out like MetaTFT's: the box (placeholder
//! "Tìm kiếm Tên Hiển Thị #Thẻ Tên", ✕ to clear) with a popup under it. One row per player:
//! round profile icon, bold Riot ID, then server + rank in the rank's colour; rows split by thin
//! lines. Order: the owner's own account ("Bạn"), search history (× removes), followed players
//! (★), live MetaTFT suggestions. With no owner configured an empty box shows how to set it.
//! Press handling lives on the rows (mouse-down), keys on the box.

use gpui_kit::component::scroll::ScrollableElement as _;
use super::super::PlayerScreen;
use super::player_profile_card::dng_label;
use super::player_profile_icon_view::profile_icon;
use super::player_rank_format::{localize_rank, rank_tier_color};
use super::player_region_picker::{SEARCH_ROW_H, region_short};
use super::player_search_history_entries::{DropdownEntry, EntryKind};
use crate::app_navigation::{NavTarget, navigate};
use crate::design_tokens::{radius, text_size, tokens};
use crate::ui::ui_button::button_icon;
use gpui_kit::component::input::{Enter, Escape, Input, MoveDown, MoveUp};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

const BOX_MIN_W: f32 = 300.;
const BOX_MAX_W: f32 = 560.;
/// Popup width (an absolute, scrollable popup needs a definite width).
const POPUP_W: f32 = 520.;
const POPUP_MAX_H: f32 = 420.;
const ROW_H: f32 = 52.;
const ICON_PX: f32 = 32.;

impl PlayerScreen {
    /// The Riot ID box (with keyboard handling) + its dropdown.
    pub(crate) fn render_search_box(&self, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let has_text = !self.input.read(cx).value().is_empty();
        let clear = div()
            .id("player-search-clear")
            .flex_none()
            .px(px(8.))
            .cursor_pointer()
            .text_color(tk.text_secondary)
            .hover(|s| s.text_color(tk.text))
            .child(button_icon("close", 14.))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                this.input.update(cx, |state, cx| state.set_value("", window, cx));
                this.input.read(cx).focus_handle(cx).focus(window, cx);
                cx.stop_propagation();
            }));
        let input_box = h_flex()
            .w_full()
            .h(px(SEARCH_ROW_H))
            .items_center()
            .rounded(px(radius::MD))
            .bg(tk.fill_secondary)
            .border_1()
            .border_color(if self.history.open { tk.accent_text } else { tk.border })
            .child(div().flex_1().min_w_0().child(Input::new(&self.input).appearance(false).h(px(SEARCH_ROW_H - 2.)).px(px(10.))))
            .when(has_text, |d| d.child(clear))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                if !this.history.over_popup {
                    this.close_history(cx);
                }
            }));
        div()
            .relative()
            .flex_1()
            .min_w(px(BOX_MIN_W))
            .max_w(px(BOX_MAX_W))
            // Captured so the keys reach the dropdown before the input's own handlers; they are
            // only consumed while the dropdown has something to do.
            .capture_action(cx.listener(|this, _: &MoveDown, _, cx| {
                if this.move_history_selection(1, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &MoveUp, _, cx| {
                if this.history.open && this.move_history_selection(-1, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &Escape, _, cx| {
                if this.history.open {
                    this.close_history(cx);
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &Enter, window, cx| {
                if this.pick_selected_history(window, cx) {
                    cx.stop_propagation();
                }
            }))
            .child(input_box)
            .children(self.render_history_popup(cx))
    }

    fn render_history_popup(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.history.open {
            return None;
        }
        let entries = self.dropdown_entries(cx);
        let typed_empty = self.input.read(cx).value().trim().is_empty();
        let owner_hint = self.history.owner.is_none() && typed_empty;
        if entries.is_empty() && !owner_hint {
            return None;
        }
        let tk = tokens(cx);
        let mut list = v_flex();
        if owner_hint {
            list = list.child(render_owner_hint(cx));
        }
        for (i, entry) in entries.iter().enumerate() {
            list = list.child(self.render_entry_row(i, entry, i + 1 < entries.len(), cx));
        }
        if !self.history.recent.is_empty() && typed_empty {
            list = list.child(
                h_flex().justify_end().px(px(12.)).py(px(6.)).border_t_1().border_color(tk.border).child(
                    div()
                        .id("player-history-clear")
                        .cursor_pointer()
                        .text_size(px(text_size::micro()))
                        .text_color(tk.text_tertiary)
                        .hover(|s| s.text_color(tk.danger))
                        .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                            this.clear_history(cx);
                            cx.stop_propagation();
                        }))
                        .child("Xóa lịch sử tra cứu"),
                ),
            );
        }
        // Positioned frame around a scrolling list: the scrollbar wrapper itself on an absolute
        // element laid out to nothing (the popup never showed).
        let popup = div()
            .id("player-history-popup")
            .absolute()
            .top(px(SEARCH_ROW_H + 4.))
            .left_0()
            .w(px(POPUP_W))
            .on_hover(cx.listener(|this, hovered: &bool, _, _| this.history.over_popup = *hovered))
            .occlude()
            .overflow_hidden()
            .rounded(px(radius::MD))
            .border_1()
            .border_color(tk.border_strong)
            .bg(tk.surface_raised)
            .shadow_lg()
            .child(list.id("player-history-list").max_h(px(POPUP_MAX_H)).overflow_y_scrollbar());
        Some(deferred(popup).with_priority(10).into_any_element())
    }

    fn render_entry_row(&self, index: usize, entry: &DropdownEntry, divider: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        let selected = self.history.selected == Some(index);
        let (pick, remove) = (entry.clone(), entry.clone());
        let (name, tag) = entry.riot_id.rsplit_once('#').map(|(n, t)| (n.to_string(), format!("#{t}"))).unwrap_or((entry.riot_id.clone(), String::new()));
        let rank = (!entry.rank_text.is_empty()).then(|| div().text_color(rank_tier_color(&entry.rank_text)).font_weight(FontWeight::SEMIBOLD).child(dng_label(&localize_rank(&entry.rank_text))));
        let marker = match entry.kind {
            EntryKind::Owner => Some(
                div()
                    .px(px(6.))
                    .rounded(px(4.))
                    .bg(tk.fill_secondary)
                    .text_size(px(text_size::micro()))
                    .text_color(tk.accent_text)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Bạn")
                    .into_any_element(),
            ),
            EntryKind::Followed => Some(div().text_color(tk.warning).child(button_icon("star", 12.)).into_any_element()),
            _ => None,
        };
        h_flex()
            .id(SharedString::from(format!("player-history-row-{index}")))
            .flex_none()
            .items_center()
            .gap(px(10.))
            .px(px(12.))
            .h(px(ROW_H))
            .cursor_pointer()
            .when(divider, |d| d.border_b_1().border_color(tk.border))
            .when(selected, |d| d.bg(tk.hover))
            .hover(|s| s.bg(tk.hover))
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, window, cx| {
                this.open_player(&pick.riot_id, &pick.region, window, cx);
                cx.stop_propagation();
            }))
            .child(profile_icon(entry.icon_id, &entry.rank_text, ICON_PX, cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(1.))
                    .child(
                        h_flex()
                            .gap(px(6.))
                            .items_center()
                            .child(
                                h_flex()
                                    .items_baseline()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(text_size::body()))
                                    .font_weight(FontWeight::BOLD)
                                    .child(name)
                                    .child(div().text_color(tk.text_secondary).font_weight(FontWeight::NORMAL).child(tag)),
                            )
                            .children(marker),
                    )
                    .child(
                        h_flex()
                            .gap(px(10.))
                            .text_size(px(text_size::micro()))
                            .text_color(tk.text_secondary)
                            .child(region_short(&entry.region).to_string())
                            .children(rank),
                    ),
            )
            .when(entry.kind == EntryKind::Recent, |d| {
                d.child(
                    div()
                        .id(SharedString::from(format!("player-history-remove-{index}")))
                        .flex_none()
                        .p(px(4.))
                        .rounded(px(4.))
                        .text_color(tk.text_tertiary)
                        .hover(|s| s.text_color(tk.danger).bg(tk.fill_secondary))
                        .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                            this.remove_history_entry(&remove.region, &remove.riot_id, cx);
                            cx.stop_propagation();
                        }))
                        .child(button_icon("close", 12.)),
                )
            })
    }
}

/// No own account yet: explains that an empty search opens it once set, with a link to the setting.
fn render_owner_hint(cx: &mut Context<PlayerScreen>) -> Div {
    let tk = tokens(cx);
    h_flex()
        .flex_none()
        .items_start()
        .gap(px(10.))
        .px(px(12.))
        .py(px(10.))
        .border_b_1()
        .border_color(tk.border)
        .child(div().pt(px(2.)).text_color(tk.accent_text).child(button_icon("info", 14.)))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(px(4.))
                .text_size(px(text_size::caption()))
                .child(div().font_weight(FontWeight::SEMIBOLD).child("Chưa thiết lập tài khoản của bạn"))
                .child(div().text_color(tk.text_secondary).child("Nhập Riot ID của bạn trong Cài đặt › Tài khoản. Sau đó bấm Tìm Kiếm khi ô để trống sẽ mở ngay lịch sử đấu của bạn."))
                .child(
                    div()
                        .id("player-owner-settings")
                        .cursor_pointer()
                        .text_color(tk.accent_text)
                        .font_weight(FontWeight::SEMIBOLD)
                        .hover(|s| s.underline())
                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                            navigate(NavTarget::OpenAccountSettings, cx);
                            cx.stop_propagation();
                        })
                        .child("Mở Cài đặt › Tài khoản"),
                ),
        )
}
