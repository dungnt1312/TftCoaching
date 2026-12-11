//! Chat history on disk (`tft_core::chat_history_store`): the current conversation is saved after
//! every turn; the History view lists saved ones, opens (continues) or deletes them. The Memory
//! view's lists are loaded here too. Small JSON files, read/written on the UI thread.

use super::{ChatEntry, ChatSidebar, PanelView};
use gpui_kit::*;
use tft_core::agent_memory_store::{forget_memory, load_memories};
use tft_core::agent_skills_store::{delete_skill, list_skills};
use tft_core::chat_answer_icons::{decorate_answer, icon_index};
use tft_core::chat_history_store::{Conversation, StoredEntry, delete_conversation, list_conversations, load_conversation, save_conversation, title_from};
use tft_core::metatft_client::now_ms;

impl ChatSidebar {
    /// Saves the current conversation (creating its file on the first save).
    pub(super) fn persist(&mut self) {
        if self.entries.is_empty() {
            return;
        }
        let first_question = self.entries.iter().find_map(|e| match e {
            ChatEntry::User { text, .. } => Some(text.as_str()),
            _ => None,
        });
        let title = title_from(first_question.unwrap_or(""));
        let entries = self
            .entries
            .iter()
            .map(|e| match e {
                ChatEntry::User { text, images } => StoredEntry::User { text: text.clone(), images: images.len() },
                ChatEntry::Step(s) => StoredEntry::Step(s.clone()),
                ChatEntry::Assistant { raw, .. } => StoredEntry::Assistant(raw.clone()),
                ChatEntry::Error(s) => StoredEntry::Error(s.clone()),
            })
            .collect();
        let id = self.chat_id.get_or_insert_with(|| now_ms().to_string()).clone();
        let conversation = Conversation { id, title, updated_ms: now_ms(), messages: self.history.clone(), entries };
        if let Err(err) = save_conversation(&conversation) {
            eprintln!("{err:#}");
        }
    }

    /// Opens a saved conversation in place of the current one (a running turn is stopped).
    pub(crate) fn open_conversation(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(saved) = load_conversation(id) else {
            self.saved_chats = list_conversations();
            cx.notify();
            return;
        };
        self.new_conversation(cx);
        let index = self.snapshot.as_ref().map(|s| icon_index(s));
        self.entries = saved
            .entries
            .into_iter()
            .map(|e| match e {
                StoredEntry::User { text, images } if images > 0 => ChatEntry::User { text: format!("{text}\n[{images} ảnh]").trim().to_string(), images: Vec::new() },
                StoredEntry::User { text, .. } => ChatEntry::User { text, images: Vec::new() },
                StoredEntry::Step(s) => ChatEntry::Step(s),
                StoredEntry::Assistant(raw) => {
                    let shown = index.as_ref().map_or_else(|| raw.clone(), |i| decorate_answer(i, &raw));
                    ChatEntry::Assistant { raw, shown }
                }
                StoredEntry::Error(s) => ChatEntry::Error(s),
            })
            .collect();
        self.history = saved.messages;
        self.chat_id = Some(saved.id);
        self.view = PanelView::Chat;
        self.scroll_to_bottom();
        cx.notify();
    }

    pub(crate) fn delete_saved_chat(&mut self, id: &str, cx: &mut Context<Self>) {
        delete_conversation(id);
        if self.chat_id.as_deref() == Some(id) {
            self.chat_id = None;
        }
        self.saved_chats = list_conversations();
        cx.notify();
    }

    /// Header buttons: open a view, or go back to the chat when it is already open.
    pub(crate) fn toggle_view(&mut self, view: PanelView, cx: &mut Context<Self>) {
        self.view = if self.view == view { PanelView::Chat } else { view };
        match self.view {
            PanelView::History => self.saved_chats = list_conversations(),
            PanelView::Memory => {
                self.memories = load_memories();
                self.skills = list_skills();
            }
            PanelView::Chat => {}
        }
        cx.notify();
    }

    pub(crate) fn delete_memory(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Err(err) = forget_memory(id) {
            eprintln!("{err:#}");
        }
        self.memories = load_memories();
        cx.notify();
    }

    pub(crate) fn remove_skill(&mut self, name: &str, cx: &mut Context<Self>) {
        delete_skill(name);
        self.skills = list_skills();
        cx.notify();
    }
}
