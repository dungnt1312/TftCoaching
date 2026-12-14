//! Prepared questions ("Hỏi AI" buttons, example chips): they are put in the composer for the
//! owner to edit and send, never sent by the app. Text already typed there is kept.

use super::{ChatSidebar, PanelView};
use gpui_kit::component::input::Position;
use gpui_kit::*;

/// Composer text after adding `prompt`: replaces an empty box or the previous prepared question
/// left untouched, else goes below what the owner typed.
fn merge_draft(current: &str, last_prompt: Option<&str>, prompt: &str) -> String {
    let typed = current.trim();
    if typed.is_empty() || typed == prompt || Some(typed) == last_prompt {
        return prompt.to_string();
    }
    format!("{}\n{prompt}", current.trim_end())
}

impl ChatSidebar {
    /// Puts `prompt` in the composer, caret at its end and focused. Works while a turn runs too.
    pub fn draft_prompt(&mut self, prompt: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.view = PanelView::Chat;
        let text = merge_draft(&self.input.read(cx).value(), self.last_prompt.as_deref(), prompt);
        self.last_prompt = Some(prompt.to_string());
        let last_line = text.matches('\n').count() as u32;
        self.input.update(cx, |state, cx| {
            state.set_value(text, window, cx);
            // The column is clamped to the line's length. This also focuses the box.
            state.set_cursor_position(Position::new(last_line, u32::MAX), window, cx);
        });
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::merge_draft;

    #[test]
    fn prompt_replaces_empty_box_or_untouched_prompt() {
        assert_eq!(merge_draft("  ", None, "B"), "B");
        assert_eq!(merge_draft("A", Some("A"), "B"), "B");
        assert_eq!(merge_draft("A", None, "A"), "A");
    }

    #[test]
    fn typed_text_is_kept() {
        assert_eq!(merge_draft("mình gõ dở\n", Some("A"), "B"), "mình gõ dở\nB");
        assert_eq!(merge_draft("A, sửa thêm", Some("A"), "B"), "A, sửa thêm\nB");
    }
}
