//! App-wide "is the AI configured?" flag (GPUI global). `ChatSidebar` sets it from the loaded /
//! saved `LlmSettings`, so every "Hỏi AI" button (comp rows, the Triển khai modal, the match modal)
//! can look locked with one tooltip; clicking one while locked opens Cài đặt › Trợ lý AI instead of
//! asking (`AppRoot`'s `NavTarget::AskAi` handler). Saving a valid provider unlocks it at once.

use gpui_kit::*;

/// Tooltip of a locked "Hỏi AI" button.
pub const AI_LOCKED_TIP: &str = "Cần cấu hình AI trong Cài đặt";

struct AiReady(bool);

impl Global for AiReady {}

/// Records the current state and redraws every window (buttons on other views read it).
pub fn set_ai_ready(ready: bool, cx: &mut App) {
    if cx.try_global::<AiReady>().is_some_and(|g| g.0 == ready) {
        return;
    }
    cx.set_global(AiReady(ready));
    cx.refresh_windows();
}

/// `true` once a provider is configured (`false` before the chat panel reported anything).
pub fn ai_ready(cx: &App) -> bool {
    cx.try_global::<AiReady>().is_some_and(|g| g.0)
}

/// Locked look for a "Hỏi AI" button: dimmed + the "configure first" tooltip. The click handler
/// stays: it reaches `AppRoot`, which opens the AI settings while locked.
pub fn gate_ask_button(button: Stateful<Div>, cx: &App) -> Stateful<Div> {
    if ai_ready(cx) {
        return button;
    }
    button.opacity(0.45).tooltip(|window, cx| gpui_kit::component::tooltip::Tooltip::new(AI_LOCKED_TIP).build(window, cx))
}
