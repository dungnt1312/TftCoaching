//! The chat panel's two library views: saved conversations ("Lịch sử": open / delete) and what
//! the agent keeps between chats ("Bộ nhớ": its memories and skills, each deletable).

use super::ChatSidebar;
use crate::design_tokens::{radius, text_size, tokens};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, button_icon, ui_button};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use crate::comp_view_parts::time_ago as ago;

fn section_title(text: &'static str, cx: &App) -> Div {
    div().pt(px(4.)).text_size(px(text_size::caption())).font_weight(FontWeight::SEMIBOLD).text_color(tokens(cx).text_secondary).child(text)
}

fn empty_note(text: &'static str, cx: &App) -> Div {
    div().text_size(px(text_size::caption())).text_color(tokens(cx).text_tertiary).child(text)
}

/// A list row: title + muted detail, with a delete button on the right.
fn row(id: ElementId, title: String, detail: String, cx: &App) -> Stateful<Div> {
    let tk = tokens(cx);
    h_flex()
        .id(id)
        .gap(px(8.))
        .px(px(10.))
        .py(px(7.))
        .rounded(px(radius::MD))
        .border_1()
        .border_color(tk.border)
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(px(2.))
                .child(div().overflow_hidden().text_ellipsis().whitespace_nowrap().child(title))
                .child(div().text_size(px(text_size::micro())).text_color(tk.text_tertiary).child(detail)),
        )
}

fn delete_button(id: ElementId, cx: &App) -> Stateful<Div> {
    ui_button(id, ButtonVariant::Ghost, ButtonSize::Sm, true, false, cx).child(button_icon("trash", 14.))
}

impl ChatSidebar {
    pub(crate) fn render_history_view(&self, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let rows = self.saved_chats.iter().enumerate().map(|(i, chat)| {
            let (open_id, delete_id) = (chat.id.clone(), chat.id.clone());
            row(ElementId::NamedInteger("saved-chat".into(), i as u64), chat.title.clone(), ago(chat.updated_ms), cx)
                .cursor_pointer()
                .hover(|s| s.bg(tk.hover))
                .on_click(cx.listener(move |this, _, _, cx| this.open_conversation(&open_id, cx)))
                .child(
                    delete_button(ElementId::NamedInteger("saved-chat-delete".into(), i as u64), cx)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.delete_saved_chat(&delete_id, cx);
                        })),
                )
        });
        v_flex()
            .gap(px(6.))
            .child(section_title("Lịch sử trò chuyện", cx))
            .when(self.saved_chats.is_empty(), |d| d.child(empty_note("Chưa có cuộc trò chuyện nào được lưu.", cx)))
            .children(rows)
    }

    pub(crate) fn render_memory_view(&self, cx: &mut Context<Self>) -> Div {
        let memories = self.memories.iter().map(|m| {
            let id = m.id;
            row(ElementId::NamedInteger("memory".into(), id), m.text.clone(), ago(m.created_ms), cx)
                .child(delete_button(ElementId::NamedInteger("memory-delete".into(), id), cx).on_click(cx.listener(move |this, _, _, cx| this.delete_memory(id, cx))))
        });
        let skills = self.skills.iter().enumerate().map(|(i, s)| {
            let name = s.name.clone();
            row(ElementId::NamedInteger("skill".into(), i as u64), s.name.clone(), s.description.clone(), cx)
                .child(delete_button(ElementId::NamedInteger("skill-delete".into(), i as u64), cx).on_click(cx.listener(move |this, _, _, cx| this.remove_skill(&name, cx))))
        });
        v_flex()
            .gap(px(6.))
            .child(section_title("Ghi nhớ về anh", cx))
            .when(self.memories.is_empty(), |d| d.child(empty_note("AI chưa ghi nhớ gì. Nói \"nhớ giúp em …\" hoặc kể mục tiêu, đội hay chơi.", cx)))
            .children(memories)
            .child(section_title("Skills (cách AI làm từng loại việc, AI tự cập nhật)", cx))
            .when(self.skills.is_empty(), |d| d.child(empty_note("Chưa có skill.", cx)))
            .children(skills)
    }
}
