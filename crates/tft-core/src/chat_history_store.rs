//! Saved AI chat conversations: one JSON file per conversation in
//! `%APPDATA%\TftCoaching\chats\<id>.json` — the wire-format messages (to continue it) and the
//! shown entries (to redraw it). Screenshots are not kept: image parts become a note and the shown
//! entry keeps only how many there were. Local only, never sent anywhere.

use crate::llm_chat_protocol::message_text;
use crate::meta_cache_store::cache_dir;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;

/// Oldest conversations beyond this are deleted on save.
pub const MAX_SAVED_CONVERSATIONS: usize = 100;
const TITLE_CHARS: usize = 60;

/// One shown line of a conversation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum StoredEntry {
    User { text: String, images: usize },
    Step(String),
    /// Raw answer text (icons are re-added when shown).
    Assistant(String),
    Error(String),
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Conversation {
    /// Creation time in ms, as text (also the file name).
    pub id: String,
    pub title: String,
    pub updated_ms: u64,
    /// OpenAI-format messages (images replaced by a note).
    pub messages: Vec<Value>,
    pub entries: Vec<StoredEntry>,
}

/// List row of a saved conversation.
#[derive(Debug, Clone, PartialEq)]
pub struct ConversationInfo {
    pub id: String,
    pub title: String,
    pub updated_ms: u64,
}

fn chats_dir() -> PathBuf {
    cache_dir().join("chats")
}

/// Ids are digits only (they become file names).
fn chat_file(id: &str) -> Option<PathBuf> {
    (!id.is_empty() && id.chars().all(|c| c.is_ascii_digit())).then(|| chats_dir().join(format!("{id}.json")))
}

/// Title from the first question (first line, shortened).
pub fn title_from(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("Ảnh chụp màn hình");
    let mut title: String = line.chars().take(TITLE_CHARS).collect();
    if line.chars().count() > TITLE_CHARS {
        title.push('…');
    }
    title
}

/// Messages without image data (a note keeps the fact that images were sent).
fn without_images(messages: &[Value]) -> Vec<Value> {
    messages
        .iter()
        .map(|m| match &m["content"] {
            Value::Array(parts) if parts.iter().any(|p| p["type"] == "image_url") => {
                let mut m = m.clone();
                m["content"] = Value::String(format!("{} [ảnh đã gửi trước đó]", message_text(&m)).trim().to_string());
                m
            }
            _ => m.clone(),
        })
        .collect()
}

pub fn save_conversation(conversation: &Conversation) -> Result<()> {
    let path = chat_file(&conversation.id).context("id cuộc trò chuyện không hợp lệ")?;
    std::fs::create_dir_all(chats_dir()).context("không tạo được thư mục chats")?;
    let stored = Conversation { messages: without_images(&conversation.messages), ..conversation.clone() };
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec(&stored)?).context("không ghi được cuộc trò chuyện")?;
    std::fs::rename(&tmp, &path).context("không ghi được cuộc trò chuyện")?;
    prune_old();
    Ok(())
}

pub fn load_conversation(id: &str) -> Option<Conversation> {
    serde_json::from_slice(&std::fs::read(chat_file(id)?).ok()?).ok()
}

pub fn delete_conversation(id: &str) {
    if let Some(path) = chat_file(id) {
        let _ = std::fs::remove_file(path);
    }
}

/// Saved conversations, most recently updated first.
pub fn list_conversations() -> Vec<ConversationInfo> {
    let Ok(dir) = std::fs::read_dir(chats_dir()) else { return Vec::new() };
    let mut out: Vec<ConversationInfo> = dir
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| serde_json::from_slice::<Conversation>(&std::fs::read(e.path()).ok()?).ok())
        .map(|c| ConversationInfo { id: c.id, title: c.title, updated_ms: c.updated_ms })
        .collect();
    out.sort_by(|a, b| b.updated_ms.cmp(&a.updated_ms));
    out
}

fn prune_old() {
    for old in list_conversations().into_iter().skip(MAX_SAVED_CONVERSATIONS) {
        delete_conversation(&old.id);
    }
}
