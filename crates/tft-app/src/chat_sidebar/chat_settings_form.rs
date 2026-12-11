//! The chat's provider settings live in Cài đặt > Trợ lý AI (`settings_view`). The panel only takes
//! the saved values (`apply_settings`, which also updates the app-wide `ai_ready_gate`) and, while
//! no provider is set, is locked: a centred empty state (icon, one sentence, "Cấu hình AI" opening
//! that section) above a disabled composer. It unlocks as soon as valid settings are saved.

use super::ChatSidebar;
use super::chat_panel_render::OpenAiSettings;
use crate::design_tokens::{radius, text_size, tokens};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, button_icon, ui_button};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use tft_core::llm_provider_settings::LlmSettings;

impl ChatSidebar {
    /// Values saved in the settings window.
    pub fn apply_settings(&mut self, settings: LlmSettings, cx: &mut Context<Self>) {
        crate::ai_ready_gate::set_ai_ready(settings.is_configured(), cx);
        self.llm = settings;
        cx.notify();
    }

    /// Locked panel body: icon, why, and the one way forward. Wraps freely at any panel width.
    pub(crate) fn render_locked_state(&self, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        v_flex()
            .flex_1()
            .min_h_0()
            .items_center()
            .justify_center()
            .gap(px(12.))
            .px(px(12.))
            .child(
                div()
                    .size(px(48.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(tk.fb_blue.opacity(0.16))
                    .text_color(tk.accent_text)
                    .child(button_icon("sparkles", 24.)),
            )
            .child(div().text_size(px(text_size::headline())).font_weight(FontWeight::SEMIBOLD).text_center().child("Chưa cấu hình AI"))
            .child(
                div()
                    .w_full()
                    .max_w(px(320.))
                    .text_center()
                    .text_size(px(text_size::caption()))
                    .text_color(tk.text_secondary)
                    .child("Nhập Base URL và Model của nhà cung cấp AI (API key nếu cần) để hỏi về meta, đồ, lõi và lịch sử đấu."),
            )
            .child(
                ui_button("chat-open-settings", ButtonVariant::Primary, ButtonSize::Md, false, false, cx)
                    .child(button_icon("settings", 14.))
                    .child("Cấu hình AI")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(OpenAiSettings))),
            )
    }

    /// Disabled look-alike of the composer (no input, Gửi disabled) while the AI is not configured.
    pub(crate) fn render_locked_composer(&self, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        v_flex()
            .flex_none()
            .gap(px(6.))
            .p(px(8.))
            .rounded(px(radius::LG))
            .border_1()
            .border_color(tk.border)
            .bg(tk.surface_subtle)
            .child(div().py(px(4.)).text_size(px(text_size::caption())).text_color(tk.text_disabled).child("Cấu hình AI để bắt đầu hỏi…"))
            .child(
                h_flex().items_center().child(div().flex_1()).child(
                    ui_button("chat-send-locked", ButtonVariant::Primary, ButtonSize::Sm, false, true, cx)
                        .child(button_icon("send", 13.))
                        .child("Gửi")
                        .tooltip(|window, cx| gpui_kit::component::tooltip::Tooltip::new(crate::ai_ready_gate::AI_LOCKED_TIP).build(window, cx)),
                ),
            )
    }
}
