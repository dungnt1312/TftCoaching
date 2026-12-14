//! AI chat sidebar (right panel, Ctrl+L): free questions to the owner's own OpenAI-compatible
//! model, run as an agent over the app's tool harness (`tft_core::llm_chat_tool_registry`): comps
//! for starting components or a described/screenshotted board, the meta tier list, stats, meta
//! shift, champion/item/augment lookups and any player's MetaTFT match history. One turn runs on
//! the background executor (`chat_turn_runner`); tool progress streams in; "Dừng" cancels it.

mod chat_answer_icon_source;
mod chat_attachments;
mod chat_dev_autostart;
mod chat_history_persist;
mod chat_library_views;
mod chat_panel_render;
mod chat_prompt_draft;
mod chat_settings_form;
mod chat_turn_runner;

pub use chat_panel_render::{CloseChat, OpenAiSettings};

use gpui_kit::component::input::{InputEvent, TextareaState};
use gpui_kit::*;
use serde_json::Value;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use tft_core::agent_memory_store::MemoryEntry;
use tft_core::agent_skills_store::Skill;
use tft_core::chat_history_store::ConversationInfo;
use tft_core::llm_provider_settings::{LlmSettings, load_llm_settings};
use tft_core::meta_snapshot::MetaSnapshot;

/// One attached screenshot: preview image + what is sent to the model.
pub(crate) struct Attachment {
    pub preview: Arc<Image>,
    pub data_url: String,
}

/// What the panel shows (the wire-format conversation lives in `ChatSidebar::history`).
pub(crate) enum ChatEntry {
    User { text: String, images: Vec<Arc<Image>> },
    /// A tool the model ran ("Tải lịch sử đấu của anh"), or a note ("Đã dừng").
    Step(String),
    /// `raw` is saved; `shown` has icons before bold names.
    Assistant { raw: String, shown: String },
    Error(String),
}

/// What the panel body shows.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum PanelView {
    Chat,
    /// Saved conversations.
    History,
    /// The agent's memories and skills.
    Memory,
}

pub struct ChatSidebar {
    pub(crate) snapshot: Option<Arc<MetaSnapshot>>,
    pub(crate) llm: LlmSettings,
    /// OpenAI-format messages of finished turns, sent again with every new question.
    history: Vec<Value>,
    pub(crate) entries: Vec<ChatEntry>,
    pub(crate) attachments: Vec<Attachment>,
    /// A turn is running (input stays editable; sending waits).
    pub(crate) busy: bool,
    /// Cancel flag of the running turn ("Dừng", new conversation).
    cancel: Option<Arc<AtomicBool>>,
    /// Bumped by "Cuộc trò chuyện mới" / opening a saved one: a turn of the old conversation is
    /// dropped when it ends.
    conversation_id: u64,
    /// File id of the current conversation (`chat_history_store`), set on its first question.
    chat_id: Option<String>,
    pub(crate) view: PanelView,
    /// Lists shown by the History / Memory views (reloaded when the view opens).
    pub(crate) saved_chats: Vec<ConversationInfo>,
    pub(crate) memories: Vec<MemoryEntry>,
    pub(crate) skills: Vec<Skill>,
    pub(crate) input: Entity<TextareaState>,
    /// Last prepared question put in the input (`chat_prompt_draft`).
    last_prompt: Option<String>,
    pub(crate) scroll: ScrollHandle,
    _subscription: Subscription,
}

impl ChatSidebar {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let llm = load_llm_settings();
        crate::ai_ready_gate::set_ai_ready(llm.is_configured(), cx);
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 8)
                .submit_on_enter(true)
                .placeholder("Hỏi AI… (Enter gửi, Shift+Enter xuống dòng, Ctrl+V dán ảnh)")
        });
        let subscription = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
            if let InputEvent::PressEnter { shift: false, .. } = event {
                this.send(window, cx);
            }
        });
        Self {
            snapshot: None,
            llm,
            history: Vec::new(),
            entries: Vec::new(),
            attachments: Vec::new(),
            busy: false,
            cancel: None,
            conversation_id: 0,
            chat_id: None,
            view: PanelView::Chat,
            saved_chats: Vec::new(),
            memories: Vec::new(),
            skills: Vec::new(),
            input,
            last_prompt: None,
            scroll: ScrollHandle::new(),
            _subscription: subscription,
        }
    }

    pub fn set_snapshot(&mut self, snapshot: Arc<MetaSnapshot>, cx: &mut Context<Self>) {
        let first = self.snapshot.is_none();
        self.snapshot = Some(snapshot);
        if first {
            self.run_dev_autostart(cx);
        }
        cx.notify();
    }

    pub fn focus_input(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.input.update(cx, |state, cx| state.focus(window, cx));
    }

    fn scroll_to_bottom(&self) {
        self.scroll.scroll_to_bottom();
    }
}
