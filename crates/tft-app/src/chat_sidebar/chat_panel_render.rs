//! Chat panel layout: header (model, new chat, settings, close; only settings + close while the AI
//! is not configured, see `chat_settings_form`), the conversation (owner bubbles
//! with screenshot thumbnails, tool steps, markdown answers), example questions when empty, and
//! the composer (attachments, auto-growing input, attach / send buttons).

use super::{ChatEntry, ChatSidebar, PanelView};
use crate::design_tokens::{radius, text_size, tokens};
use crate::ui::ui_badges::Tone;
use crate::ui::ui_button::{ButtonSize, ButtonVariant, button_icon, ui_button};
use crate::ui::ui_feedback::ui_feedback;
use gpui_kit::component::input::Textarea;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::text::TextView;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::sync::Arc;

/// Asked by the root to close the panel (the header's × button).
pub struct CloseChat;
impl EventEmitter<CloseChat> for ChatSidebar {}

/// Asks the root to open Cài đặt > Trợ lý AI.
pub struct OpenAiSettings;
impl EventEmitter<OpenAiSettings> for ChatSidebar {}

/// Example questions shown on an empty conversation (click = put in the input).
const SUGGESTIONS: [&str; 4] = [
    "Khởi đầu Kiếm B.F. + Cung Gỗ + Giáp Lưới nên chơi hướng nào?",
    "Đọc lịch sử đấu của anh, phân tích điểm mạnh, yếu",
    "Xem lịch sử đấu của Tên#TAG, phân tích lối chơi",
    "Đang 3-2, nên chọn lõi nào với đội hình như này? (Ctrl+V dán ảnh chụp màn hình)",
];
const THUMB_PX: f32 = 56.;

fn thumbnail(image: &Arc<Image>) -> Div {
    div().size(px(THUMB_PX)).rounded(px(radius::MD)).overflow_hidden().child(img(image.clone()).size_full().object_fit(ObjectFit::Cover))
}

impl ChatSidebar {
    /// No provider configured → the panel is locked. Not while a turn is running: the owner must
    /// still see the transcript and the stop button of that turn.
    fn panel_locked(&self) -> bool {
        !self.llm.is_configured() && !self.busy
    }

    fn render_header(&self, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let configured = !self.panel_locked();
        let tip =|text: &'static str| move |window: &mut Window, cx: &mut App| gpui_kit::component::tooltip::Tooltip::new(text).build(window, cx);
        h_flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .child(button_icon("sparkles", 16.))
            .child(div().flex_none().font_weight(FontWeight::SEMIBOLD).child("Trợ lý AI"))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(text_size::micro()))
                    .text_color(tk.text_tertiary)
                    .when(configured, |d| d.child(self.llm.model.clone())),
            )
            .when(configured, |d| d.child(
                ui_button("chat-new", ButtonVariant::Ghost, ButtonSize::Sm, true, false, cx)
                    .child(button_icon("plus", 15.))
                    .tooltip(tip("Cuộc trò chuyện mới"))
                    .on_click(cx.listener(|this, _, _, cx| this.new_conversation(cx))),
            )
            .child(
                ui_button("chat-history", ButtonVariant::Ghost, ButtonSize::Sm, true, false, cx)
                    .when(self.view == PanelView::History, |d| d.text_color(tk.accent_text).bg(tk.fill_secondary))
                    .child(button_icon("clock", 15.))
                    .tooltip(tip("Lịch sử trò chuyện"))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_view(PanelView::History, cx))),
            )
            .child(
                ui_button("chat-memory", ButtonVariant::Ghost, ButtonSize::Sm, true, false, cx)
                    .when(self.view == PanelView::Memory, |d| d.text_color(tk.accent_text).bg(tk.fill_secondary))
                    .child(button_icon("file-text", 15.))
                    .tooltip(tip("Bộ nhớ & skills của AI"))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_view(PanelView::Memory, cx))),
            ))
            .child(
                ui_button("chat-settings", ButtonVariant::Ghost, ButtonSize::Sm, true, false, cx)
                    .child(button_icon("settings", 15.))
                    .tooltip(tip("Cài đặt AI"))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(OpenAiSettings))),
            )
            .child(
                ui_button("chat-close", ButtonVariant::Ghost, ButtonSize::Sm, true, false, cx)
                    .child(button_icon("close", 15.))
                    .tooltip(tip("Đóng (Ctrl+L)"))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(CloseChat))),
            )
    }

    fn render_empty(&self, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let chips = SUGGESTIONS.iter().enumerate().map(|(i, text)| {
            div()
                .id(("chat-suggestion", i))
                .px(px(10.))
                .py(px(7.))
                .rounded(px(radius::MD))
                .border_1()
                .border_color(tk.border)
                .text_size(px(text_size::caption()))
                .cursor_pointer()
                .hover(|s| s.bg(tk.hover))
                .child(*text)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.input.update(cx, |state, cx| state.set_value(*text, window, cx));
                    this.focus_input(window, cx);
                }))
        });
        v_flex()
            .gap(px(8.))
            .child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(
                "Hỏi bất cứ điều gì về meta, đồ, lõi, lịch sử đấu. AI tự tra dữ liệu MetaTFT trong app; ảnh và câu hỏi được gửi tới nhà cung cấp AI anh đã cài.",
            ))
            .children(chips)
    }

    fn render_entry(&self, index: usize, entry: &ChatEntry, cx: &mut Context<Self>) -> AnyElement {
        let tk = tokens(cx);
        match entry {
            ChatEntry::User { text, images } => h_flex()
                .justify_end()
                .child(
                    v_flex()
                        .max_w(relative(0.88))
                        .gap(px(6.))
                        .px(px(10.))
                        .py(px(7.))
                        .rounded(px(radius::LG))
                        .bg(tk.fill_secondary)
                        .when(!images.is_empty(), |d| d.child(h_flex().gap(px(6.)).flex_wrap().children(images.iter().map(thumbnail))))
                        .when(!text.is_empty(), |d| d.child(text.clone())),
                )
                .into_any_element(),
            ChatEntry::Step(label) => {
                div().text_size(px(text_size::micro())).text_color(tk.text_tertiary).child(format!("↳ {label}")).into_any_element()
            }
            ChatEntry::Assistant { shown, .. } => TextView::markdown(SharedString::from(format!("chat-answer-{index}")), shown.clone())
                .image_source(super::chat_answer_icon_source::answer_image_source)
                .selectable(true)
                .into_any_element(),
            ChatEntry::Error(message) => ui_feedback(Tone::Danger, None, message.clone(), None, cx).into_any_element(),
        }
    }

    fn render_composer(&self, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let weak = cx.entity().downgrade();
        let attachments = self.attachments.iter().enumerate().map(|(i, a)| {
            div().relative().child(thumbnail(&a.preview)).child(
                div()
                    .id(("chat-attachment-remove", i))
                    .absolute()
                    .top(px(2.))
                    .right(px(2.))
                    .rounded_full()
                    .bg(tk.scrim)
                    .text_color(tk.white)
                    .cursor_pointer()
                    .child(button_icon("close", 12.))
                    .on_click(cx.listener(move |this, _, _, cx| this.remove_attachment(i, cx))),
            )
        });
        let can_send = !self.busy && self.snapshot.is_some();
        v_flex()
            .flex_none()
            .gap(px(6.))
            .p(px(8.))
            .rounded(px(radius::LG))
            .border_1()
            .border_color(tk.border_strong)
            .bg(tk.surface)
            .when(!self.attachments.is_empty(), |d| d.child(h_flex().gap(px(6.)).flex_wrap().children(attachments)))
            .child(Textarea::new(&self.input).appearance(false).on_paste(Self::paste_handler(weak)))
            .child(
                h_flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        ui_button("chat-attach", ButtonVariant::Ghost, ButtonSize::Sm, true, false, cx)
                            .child(button_icon("image", 15.))
                            .tooltip(|window, cx| gpui_kit::component::tooltip::Tooltip::new("Đính kèm ảnh (hoặc Ctrl+V)").build(window, cx))
                            .on_click(cx.listener(|this, _, _, cx| this.pick_images(cx))),
                    )
                    .child(div().flex_1())
                    .child(if self.busy {
                        ui_button("chat-stop", ButtonVariant::Secondary, ButtonSize::Sm, false, false, cx)
                            .child(crate::ui::ui_button::button_icon("stop", 13.)).child("Dừng")
                            .on_click(cx.listener(|this, _, _, cx| this.stop(cx)))
                    } else {
                        ui_button("chat-send", ButtonVariant::Primary, ButtonSize::Sm, false, !can_send, cx)
                            .child(crate::ui::ui_button::button_icon("send", 13.)).child("Gửi")
                            .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
                    }),
            )
    }
}

impl Render for ChatSidebar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let entries: Vec<AnyElement> = (0..self.entries.len()).map(|i| self.render_entry(i, &self.entries[i], cx)).collect();
        let list = v_flex()
            .id("chat-messages")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .gap(px(10.))
            .pr(px(4.))
            .when(self.entries.is_empty(), |d| d.child(self.render_empty(cx)))
            .children(entries)
            .when(self.busy, |d| d.child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child("Đang suy nghĩ…")));
        // Scrollbar on the non-scrolling parent so the thumb stays put while the list scrolls.
        let messages = div().relative().flex_1().min_h_0().child(list).vertical_scrollbar(&self.scroll);
        v_flex()
            .size_full()
            .gap(px(10.))
            .p(px(12.))
            .bg(tk.canvas)
            .border_l_1()
            .border_color(tk.border)
            .child(self.render_header(cx))
            .map(|d| match self.view {
                // No provider yet: the whole panel is locked (empty state + disabled composer).
                _ if self.panel_locked() => d.child(self.render_locked_state(cx)).child(self.render_locked_composer(cx)),
                PanelView::Chat => d.child(messages).child(self.render_composer(cx)),
                PanelView::History => d.child(div().id("chat-history-list").flex_1().min_h_0().overflow_y_scrollbar().child(self.render_history_view(cx))),
                PanelView::Memory => d.child(div().id("chat-memory-list").flex_1().min_h_0().overflow_y_scrollbar().child(self.render_memory_view(cx))),
            })
    }
}
