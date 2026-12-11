//! Look of the search box dropdown of the Player page: the Riot ID box with a popup under it
//! listing "Gần đây" (region chip, Riot ID, time ago, × remove, "Xóa lịch sử"), "Đang theo dõi"
//! and live suggestions. Press handling lives on the rows (mouse-down), keys on the box.

use gpui_kit::component::scroll::ScrollableElement as _;
use super::super::PlayerScreen;
use super::player_search_history_entries::{DropdownEntry, EntryKind};
use crate::design_tokens::{radius, text_size, tokens};
use gpui_kit::component::input::{Enter, Escape, Input, MoveDown, MoveUp};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

const BOX_W: f32 = 260.;
const POPUP_W: f32 = 400.;
const POPUP_MAX_H: f32 = 380.;

impl PlayerScreen {
    /// The Riot ID box (with keyboard handling) + its dropdown.
    pub(crate) fn render_search_box(&self, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let input_box = div()
            .w(px(BOX_W))
            .rounded(px(radius::MD))
            .bg(tk.fill_secondary)
            .child(Input::new(&self.input).appearance(false).h(px(32.)).px(px(10.)))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                if !this.history.over_popup {
                    this.close_history(cx);
                }
            }));
        div()
            .relative()
            .flex_none()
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
        if entries.is_empty() {
            return None;
        }
        let tk = tokens(cx);
        let mut list = v_flex().gap(px(1.)).p(px(6.));
        let mut last: Option<EntryKind> = None;
        for (i, entry) in entries.iter().enumerate() {
            if last != Some(entry.kind) {
                last = Some(entry.kind);
                list = list.child(self.render_section_header(entry.kind, cx));
            }
            list = list.child(self.render_entry_row(i, entry, cx));
        }
        let popup = list
            .id("player-history-popup")
            .absolute()
            .top(px(36.))
            .left_0()
            .w(px(POPUP_W))
            .max_h(px(POPUP_MAX_H))
            .on_hover(cx.listener(|this, hovered: &bool, _, _| this.history.over_popup = *hovered))
            .overflow_y_scrollbar()
            .occlude()
            .rounded(px(radius::MD))
            .border_1()
            .border_color(tk.border_strong)
            .bg(tk.surface_raised)
            .shadow_lg();
        Some(deferred(popup).with_priority(10).into_any_element())
    }

    fn render_section_header(&self, kind: EntryKind, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        h_flex()
            .items_center()
            .justify_between()
            .px(px(8.))
            .pt(px(6.))
            .pb(px(2.))
            .text_size(px(text_size::micro()))
            .text_color(tk.text_tertiary)
            .font_weight(FontWeight::SEMIBOLD)
            .child(kind.section_title())
            .when(kind == EntryKind::Recent, |d| {
                d.child(
                    div()
                        .id("player-history-clear")
                        .cursor_pointer()
                        .text_color(tk.text_secondary)
                        .hover(|s| s.text_color(tk.danger))
                        .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                            this.clear_history(cx);
                            cx.stop_propagation();
                        }))
                        .child("Xóa lịch sử"),
                )
            })
    }

    fn render_entry_row(&self, index: usize, entry: &DropdownEntry, cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        let selected = self.history.selected == Some(index);
        let (pick, remove) = (entry.clone(), entry.clone());
        h_flex()
            .id(SharedString::from(format!("player-history-row-{index}")))
            .items_center()
            .gap(px(8.))
            .px(px(8.))
            .h(px(30.))
            .rounded(px(radius::MD/2.))
            .cursor_pointer()
            .when(selected, |d| d.bg(tk.hover))
            .hover(|s| s.bg(tk.hover))
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, window, cx| {
                this.open_player(&pick.riot_id, &pick.region, window, cx);
                cx.stop_propagation();
            }))
            .child(
                div()
                    .flex_none()
                    .w(px(40.))
                    .py(px(1.))
                    .rounded(px(4.))
                    .bg(tk.fill_secondary)
                    .text_size(px(text_size::micro()))
                    .text_color(tk.text_secondary)
                    .text_center()
                    .child(entry.region.clone()),
            )
            .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(text_size::caption())).child(entry.riot_id.clone()))
            .when(!entry.note.is_empty(), |d| d.child(div().flex_none().text_size(px(text_size::micro())).text_color(tk.text_tertiary).child(entry.note.clone())))
            .when(entry.kind == EntryKind::Recent, |d| {
                d.child(
                    div()
                        .id(SharedString::from(format!("player-history-remove-{index}")))
                        .flex_none()
                        .px(px(5.))
                        .rounded(px(4.))
                        .text_color(tk.text_tertiary)
                        .hover(|s| s.text_color(tk.danger).bg(tk.fill_secondary))
                        .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                            this.remove_history_entry(&remove.region, &remove.riot_id, cx);
                            cx.stop_propagation();
                        }))
                        .child(crate::ui::ui_button::button_icon("close", 12.)),
                )
            })
    }
}
