//! The chat's provider settings now live in Cài đặt > Trợ lý AI (`settings_view`). The panel only
//! takes the saved values (`apply_settings`) and, while no provider is set, shows a one-line notice
//! with a button that opens that section.

use super::ChatSidebar;
use super::chat_panel_render::OpenAiSettings;
use crate::design_tokens::{radius, text_size, tokens};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, button_icon, ui_button};
use gpui_kit::component::h_flex;
use gpui_kit::*;
use tft_core::llm_provider_settings::LlmSettings;

impl ChatSidebar {
    /// Values saved in the settings window.
    pub fn apply_settings(&mut self, settings: LlmSettings, cx: &mut Context<Self>) {
        self.llm = settings;
        cx.notify();
    }

    /// "Chưa cấu hình AI" + "Mở cài đặt", only while the provider is missing.
    pub(crate) fn render_setup_notice(&self, cx: &mut Context<Self>) -> Option<Div> {
        if self.llm.is_configured() {
            return None;
        }
        let tk = tokens(cx);
        Some(
            h_flex()
                .flex_none()
                .gap(px(10.))
                .items_center()
                .p(px(10.))
                .rounded(px(radius::MD))
                .border_1()
                .border_color(tk.border)
                .child(div().flex_1().text_size(px(text_size::caption())).text_color(tk.text_secondary).child("Chưa cấu hình AI: nhập Base URL, Model (và API key nếu cần)."))
                .child(
                    ui_button("chat-open-settings", ButtonVariant::Primary, ButtonSize::Sm, false, false, cx)
                        .child(button_icon("settings", 13.))
                        .child("Mở cài đặt")
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(OpenAiSettings))),
                ),
        )
    }
}
