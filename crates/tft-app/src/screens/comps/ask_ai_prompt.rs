//! "Hỏi AI" button of a comp (row + "Triển khai" modal header): opens the chat panel with a ready prompt in its input that
//! points the agent at the `huong-dan-doi-hinh` skill and the `get_comp_details` tool. Locked (dimmed,
//! "configure first" tooltip, click opens the AI settings) while no AI provider is set.

use crate::ai_ready_gate::{ai_ready, gate_ask_button};
use crate::app_navigation::{NavTarget, navigate};
use gpui_kit::prelude::FluentBuilder as _;
use crate::ui::ui_button::{ButtonSize, ButtonVariant, IconButtonVariant, ui_button, ui_icon_button};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::*;

/// Vietnamese prompt for "teach me this comp"; the tool / skill names must match
/// `tft_core::llm_chat_tool_meta::GetCompDetails` (arg `name`) and the default skill file.
pub fn comp_ask_ai_prompt(title: &str, comp_id: &str) -> String {
    format!(
        "Hướng dẫn tôi chơi đội hình {title} (id {comp_id}) theo skill huong-dan-doi-hinh: dùng get_comp_details (name = \"{title}\") để lấy dữ liệu, \
         nói cách vào đội từ đầu trận, lên cấp khi nào, chủ lực + đồ, tướng cần mở khóa, đội khắc chế và mẹo đặt vị trí."
    )
}

/// Small secondary "Hỏi AI" button. Stops the click from also toggling the row it sits on.
pub fn ask_ai_button(scope: &str, comp_id: &str, title: &str, variant: ButtonVariant, cx: &App) -> Stateful<Div> {
    let prompt = comp_ask_ai_prompt(title, comp_id);
    let button = ui_button(SharedString::from(format!("{scope}-ask-ai-{comp_id}")), variant, ButtonSize::Sm, false, false, cx)
        .flex_none()
        .child(crate::ui::ui_button::button_icon("sparkles", 13.)).child("Hỏi AI")
        .when(ai_ready(cx), |b| b.tooltip(|window, cx| Tooltip::new("Mở chat AI với câu hỏi soạn sẵn về đội hình này").build(window, cx)))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            navigate(NavTarget::AskAi(prompt.clone()), cx);
        });
    gate_ask_button(button, cx)
}

/// Icon-only "Hỏi AI" (sparkles) for the comp row's MetaTFT-style action icons.
pub fn ask_ai_icon_button(scope: &str, comp_id: &str, title: &str, cx: &App) -> Stateful<Div> {
    let prompt = comp_ask_ai_prompt(title, comp_id);
    let button = ui_icon_button(SharedString::from(format!("{scope}-ask-ai-{comp_id}")), "sparkles", IconButtonVariant::Ghost, ButtonSize::Sm, false, false, cx)
        .when(ai_ready(cx), |b| b.tooltip(|window, cx| Tooltip::new("Hỏi AI — câu hỏi soạn sẵn về đội hình này").build(window, cx)))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            navigate(NavTarget::AskAi(prompt.clone()), cx);
        });
    gate_ask_button(button, cx)
}

#[cfg(test)]
mod tests {
    use super::comp_ask_ai_prompt;

    #[test]
    fn prompt_names_comp_tool_and_skill() {
        let p = comp_ask_ai_prompt("Cổ Điển Jhin", "c123");
        assert!(p.contains("Cổ Điển Jhin") && p.contains("id c123"));
        assert!(p.contains("get_comp_details") && p.contains("huong-dan-doi-hinh"));
    }
}
