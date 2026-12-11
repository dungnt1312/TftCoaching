//! Running chat turns: send the typed question (+ screenshots), run `run_chat_turn` on the
//! background executor, stream tool steps into the panel, apply the answer, and stop / reset.

use super::{ChatEntry, ChatSidebar, PanelView};
use gpui_kit::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tft_core::chat_answer_icons::{decorate_answer, icon_index};
use tft_core::llm_chat_agent_loop::{CANCELLED, run_chat_turn};
use tft_core::llm_chat_protocol::user_message;
use tft_core::llm_chat_tool_player::{FALLBACK_REGION, PlayerContext};
use tft_core::llm_chat_tools::ChatTools;
use tft_core::player_profile::load_last_search;

impl ChatSidebar {
    /// Who "anh" is: the Riot ID from the settings, else the player last searched in the app. The
    /// last search's region is used only when that search was the owner (not a looked-up friend).
    fn player_context(&self) -> PlayerContext {
        let last = load_last_search();
        let configured = self.llm.owner_riot_id.trim();
        let owner = if configured.is_empty() { last.as_ref().map(|l| l.1.clone()).unwrap_or_default() } else { configured.to_string() };
        let saved_region = self.llm.owner_region.trim();
        let region = if !configured.is_empty() && !saved_region.is_empty() {
            saved_region.to_string()
        } else {
            last.filter(|l| l.1.trim().eq_ignore_ascii_case(&owner)).map(|l| l.0).unwrap_or_else(|| FALLBACK_REGION.to_string())
        };
        PlayerContext { owner_riot_id: owner, region }
    }

    /// "Dừng": the running turn stops before its next request / tool call.
    pub(crate) fn stop(&mut self, cx: &mut Context<Self>) {
        if let Some(flag) = &self.cancel {
            flag.store(true, Ordering::Relaxed);
        }
        cx.notify();
    }

    pub(crate) fn new_conversation(&mut self, cx: &mut Context<Self>) {
        self.stop(cx);
        self.conversation_id += 1;
        self.history.clear();
        self.entries.clear();
        self.attachments.clear();
        self.busy = false;
        self.cancel = None;
        self.chat_id = None;
        self.view = PanelView::Chat;
        cx.notify();
    }

    /// Sends the typed text (+ attached screenshots) and clears the input.
    pub(crate) fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.input.read(cx).value().trim().to_string();
        if self.submit(text, cx) {
            self.input.update(cx, |state, cx| state.set_value("", window, cx));
        }
    }

    /// Starts one turn with `text` + the attachments in the background; false when nothing was sent.
    pub(crate) fn submit(&mut self, text: String, cx: &mut Context<Self>) -> bool {
        if self.busy || (text.is_empty() && self.attachments.is_empty()) {
            return false;
        }
        if !self.llm.is_configured() {
            cx.emit(super::chat_panel_render::OpenAiSettings);
            self.entries.push(ChatEntry::Error("Chưa cấu hình AI: nhập Base URL và Model trong Cài đặt > Trợ lý AI.".into()));
            cx.notify();
            return false;
        }
        let Some(snapshot) = self.snapshot.clone() else {
            self.entries.push(ChatEntry::Error("Đang tải dữ liệu meta, thử lại sau vài giây.".into()));
            cx.notify();
            return false;
        };
        let attachments = std::mem::take(&mut self.attachments);
        let urls: Vec<String> = attachments.iter().map(|a| a.data_url.clone()).collect();
        self.history.push(user_message(&text, &urls));
        self.entries.push(ChatEntry::User { text, images: attachments.into_iter().map(|a| a.preview).collect() });
        self.busy = true;
        self.scroll_to_bottom();
        cx.notify();

        let settings = self.llm.clone();
        let tools = ChatTools::new(snapshot, self.player_context());
        let history = self.history.clone();
        let conversation = self.conversation_id;
        let cancel = Arc::new(AtomicBool::new(false));
        self.cancel = Some(cancel.clone());
        let (step_tx, step_rx) = async_channel::unbounded::<String>();
        let task = cx.background_spawn(async move {
            run_chat_turn(&settings, &tools, &history, &|step| { let _ = step_tx.send_blocking(step); }, &cancel)
        });
        cx.spawn(async move |this, cx| {
            // The sender is dropped when the turn ends, which ends this loop.
            while let Ok(step) = step_rx.recv().await {
                let alive = this.update(cx, |chat, cx| {
                    if chat.conversation_id == conversation {
                        chat.entries.push(ChatEntry::Step(step));
                        chat.scroll_to_bottom();
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    return;
                }
            }
            let result = task.await;
            this.update(cx, |chat, cx| {
                if chat.conversation_id != conversation {
                    return;
                }
                chat.busy = false;
                chat.cancel = None;
                match result {
                    Ok(turn) => {
                        chat.history.extend(turn.new_messages);
                        // Display copy with icons before bold names; the history keeps the raw text.
                        let shown = match &chat.snapshot {
                            Some(s) => decorate_answer(&icon_index(s), &turn.answer),
                            None => turn.answer.clone(),
                        };
                        chat.entries.push(ChatEntry::Assistant { raw: turn.answer, shown });
                    }
                    Err(err) => {
                        // Drop the unanswered question so the next one starts from a clean state.
                        chat.history.pop();
                        let text = format!("{err:#}");
                        chat.entries.push(if text == CANCELLED { ChatEntry::Step(text) } else { ChatEntry::Error(text) });
                    }
                }
                chat.persist();
                chat.scroll_to_bottom();
                cx.notify();
            })
            .ok();
        })
        .detach();
        true
    }
}
