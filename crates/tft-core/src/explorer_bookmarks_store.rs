//! Saved filter sets of the Explorer page in `%APPDATA%\TftCoaching\explorer-bookmarks.json`:
//! bookmarks the user named, plus the last few filter sets that loaded ("Gần đây").
//! Loading is tolerant: one bad entry never loses the others, and a file that is not JSON at all is
//! kept as `.bad` (the recent list is saved automatically and would overwrite it).

use crate::meta_cache_store::{cache_dir, write_file_atomic};
use crate::metatft_explorer_query::ExplorerQuery;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

pub const MAX_BOOKMARKS: usize = 50;
pub const MAX_RECENT: usize = 10;
/// Characters kept of a bookmark name. Generous: a name defaults to the conditions as text, and two
/// long ones cut to the same start would overwrite each other.
const MAX_NAME: usize = 300;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExplorerBookmark {
    pub name: String,
    pub query: ExplorerQuery,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ExplorerBookmarks {
    /// Newest first.
    pub bookmarks: Vec<ExplorerBookmark>,
    /// Newest first, at most `MAX_RECENT`.
    pub recent: Vec<ExplorerQuery>,
}

fn clean_name(name: &str) -> String {
    name.trim().chars().take(MAX_NAME).collect::<String>().trim_end().to_string()
}

impl ExplorerBookmarks {
    /// Saves `query` under `name` (same name = overwrite), newest first. A full list is refused
    /// rather than silently dropping the oldest bookmark.
    pub fn add(&mut self, name: &str, query: &ExplorerQuery) -> Result<()> {
        let name = clean_name(name);
        ensure!(!query.is_empty(), "Chưa có điều kiện nào để lưu");
        ensure!(!name.is_empty(), "Chưa đặt tên bộ lọc");
        let exists = self.bookmarks.iter().any(|b| b.name == name);
        ensure!(exists || self.bookmarks.len() < MAX_BOOKMARKS, "Chỉ lưu tối đa {MAX_BOOKMARKS} bộ lọc, hãy xoá bớt trước");
        self.bookmarks.retain(|b| b.name != name);
        self.bookmarks.insert(0, ExplorerBookmark { name, query: query.clone() });
        Ok(())
    }

    pub fn remove(&mut self, name: &str) {
        self.bookmarks.retain(|b| b.name != name);
    }

    /// Puts `query` at the top of the recent list; returns whether the list changed. A query built
    /// up condition by condition keeps one line: the newest entry is replaced when `query` extends it.
    pub fn record_recent(&mut self, query: &ExplorerQuery) -> bool {
        if query.is_empty() || self.recent.first() == Some(query) {
            return false;
        }
        if self.recent.first().is_some_and(|last| query.contains_all(last)) {
            self.recent.remove(0);
        }
        self.recent.retain(|q| q != query);
        self.recent.insert(0, query.clone());
        self.recent.truncate(MAX_RECENT);
        true
    }

    pub fn load() -> Self {
        Self::load_from(&store_file())
    }

    pub fn save(&self) -> Result<()> {
        self.save_to(&store_file())
    }

    pub fn load_from(path: &Path) -> Self {
        let Ok(bytes) = std::fs::read(path) else { return Self::default() };
        let Ok(value) = serde_json::from_slice::<Value>(&bytes) else {
            let _ = std::fs::rename(path, path.with_extension("json.bad"));
            return Self::default();
        };
        let list = |key: &str| value.get(key).and_then(Value::as_array).cloned().unwrap_or_default();
        let mut out = Self::default();
        for b in list("bookmarks").into_iter().filter_map(|v| serde_json::from_value::<ExplorerBookmark>(v).ok()) {
            let name = clean_name(&b.name);
            let Some(query) = b.query.normalized() else { continue };
            if !name.is_empty() && out.bookmarks.len() < MAX_BOOKMARKS && !out.bookmarks.iter().any(|o| o.name == name) {
                out.bookmarks.push(ExplorerBookmark { name, query });
            }
        }
        for query in list("recent").into_iter().filter_map(|v| serde_json::from_value::<ExplorerQuery>(v).ok()?.normalized()) {
            if out.recent.len() < MAX_RECENT && !out.recent.contains(&query) {
                out.recent.push(query);
            }
        }
        out
    }

    pub fn save_to(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("không tạo được {}", dir.display()))?;
        }
        write_file_atomic(path, &serde_json::to_vec_pretty(self)?).context("không ghi được explorer-bookmarks.json")
    }
}

fn store_file() -> PathBuf {
    cache_dir().join("explorer-bookmarks.json")
}
