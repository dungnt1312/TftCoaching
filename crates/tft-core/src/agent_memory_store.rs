//! Long-term memory of the AI chat: short facts the model chose to keep across conversations
//! (the owner's goals, favourite comps, preferences, corrections). Stored in
//! `%APPDATA%\TftCoaching\agent-memory.json`; every entry goes into the system prompt, so the
//! list is kept small. The model adds with `save_memory` and removes with `forget_memory`; the
//! owner can delete entries in the chat panel.

use crate::meta_cache_store::cache_dir;
use crate::metatft_client::now_ms;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const MAX_MEMORIES: usize = 60;
pub const MAX_MEMORY_CHARS: usize = 300;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemoryEntry {
    pub id: u64,
    pub text: String,
    pub created_ms: u64,
}

fn memory_file() -> PathBuf {
    cache_dir().join("agent-memory.json")
}

/// Saved memories, oldest first.
pub fn load_memories() -> Vec<MemoryEntry> {
    std::fs::read(memory_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn store(entries: &[MemoryEntry]) -> Result<()> {
    std::fs::create_dir_all(cache_dir()).context("không tạo được thư mục dữ liệu")?;
    std::fs::write(memory_file(), serde_json::to_vec_pretty(entries)?).context("không ghi được agent-memory.json")
}

/// Adds a memory (an identical one is not duplicated); the oldest is dropped past `MAX_MEMORIES`.
pub fn save_memory(text: &str) -> Result<MemoryEntry> {
    let text = text.trim();
    anyhow::ensure!(!text.is_empty() && text.chars().count() <= MAX_MEMORY_CHARS, "Ghi nhớ phải có nội dung, tối đa {MAX_MEMORY_CHARS} ký tự");
    let mut entries = load_memories();
    if let Some(same) = entries.iter().find(|e| e.text.eq_ignore_ascii_case(text)) {
        return Ok(same.clone());
    }
    let id = entries.iter().map(|e| e.id).max().unwrap_or(0) + 1;
    let entry = MemoryEntry { id, text: text.to_string(), created_ms: now_ms() };
    entries.push(entry.clone());
    if entries.len() > MAX_MEMORIES {
        let extra = entries.len() - MAX_MEMORIES;
        entries.drain(..extra);
    }
    store(&entries)?;
    Ok(entry)
}

/// Removes a memory by id; false when there was none.
pub fn forget_memory(id: u64) -> Result<bool> {
    let mut entries = load_memories();
    let before = entries.len();
    entries.retain(|e| e.id != id);
    if entries.len() == before {
        return Ok(false);
    }
    store(&entries)?;
    Ok(true)
}
