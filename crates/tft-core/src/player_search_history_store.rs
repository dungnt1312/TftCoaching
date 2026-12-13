//! Search history of the Player page ("Gần đây" dropdown under the search box): the last Riot IDs
//! whose profile loaded, most recent first, kept in `player-search-history.json` of the cache dir.
//! Only (region, Riot ID in MetaTFT's spelling, last view time) is stored. Loading is lenient: a
//! missing / corrupt file is an empty list and a bad entry never loses the others.

use crate::followed_players_store::FollowedPlayer;
use crate::meta_cache_store::{cache_dir, write_file_atomic};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;

/// Entries kept (oldest dropped first).
pub const MAX_HISTORY: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchHistoryEntry {
    /// MetaTFT's upper-case platform ("VN2").
    pub region: String,
    pub riot_id: String,
    pub last_viewed_ms: u64,
    /// Ranked rank when last viewed ("GOLD I 34 LP"); empty when unranked / older files.
    #[serde(default)]
    pub rank_text: String,
    /// League profile icon id when last viewed (0 = unknown).
    #[serde(default)]
    pub profile_icon_id: u32,
}

impl SearchHistoryEntry {
    /// Case-insensitive identity (same rule as followed players).
    fn key(&self) -> String {
        FollowedPlayer::new(&self.region, &self.riot_id).key()
    }
}

/// Moves / inserts `(region, riot_id)` at the front (newest first, deduped case-insensitively,
/// capped at `MAX_HISTORY`). Blank Riot IDs are ignored.
pub fn record_view(list: &mut Vec<SearchHistoryEntry>, region: &str, riot_id: &str, now_ms: u64) {
    let riot_id = riot_id.trim();
    if riot_id.is_empty() {
        return;
    }
    let entry = SearchHistoryEntry { region: region.trim().to_uppercase(), riot_id: riot_id.to_string(), last_viewed_ms: now_ms, rank_text: String::new(), profile_icon_id: 0 };
    let key = entry.key();
    list.retain(|e| e.key() != key);
    list.insert(0, entry);
    list.truncate(MAX_HISTORY);
}

/// Removes one entry; returns whether it existed.
pub fn remove_entry(list: &mut Vec<SearchHistoryEntry>, region: &str, riot_id: &str) -> bool {
    let key = FollowedPlayer::new(region, riot_id).key();
    let before = list.len();
    list.retain(|e| e.key() != key);
    list.len() != before
}

/// Parses the saved JSON leniently: skips invalid / blank / duplicate entries, newest first.
pub fn parse_history(text: &str) -> Vec<SearchHistoryEntry> {
    let saved: Vec<serde_json::Value> = serde_json::from_str(text).unwrap_or_default();
    let mut out: Vec<SearchHistoryEntry> = saved.into_iter().filter_map(|v| serde_json::from_value::<SearchHistoryEntry>(v).ok()).filter(|e| !e.riot_id.trim().is_empty()).collect();
    out.sort_by(|a, b| b.last_viewed_ms.cmp(&a.last_viewed_ms));
    let mut seen = std::collections::HashSet::new();
    out.retain(|e| seen.insert(e.key()));
    out.truncate(MAX_HISTORY);
    out
}

fn store_file() -> std::path::PathBuf {
    cache_dir().join("player-search-history.json")
}

pub fn load_history() -> Vec<SearchHistoryEntry> {
    std::fs::read_to_string(store_file()).map(|t| parse_history(&t)).unwrap_or_default()
}

/// Serializes every load-modify-save of the history file (UI thread and background tasks both write).
static HISTORY_LOCK: Mutex<()> = Mutex::new(());

/// Writes the list via temp file + rename, so a reader never sees a half-written file. Callers that
/// modify the existing list should use `update_history` so the read-modify-write is not interleaved.
pub fn save_history(list: &[SearchHistoryEntry]) -> Result<()> {
    let dir = cache_dir();
    std::fs::create_dir_all(&dir).with_context(|| format!("không tạo được {}", dir.display()))?;
    write_file_atomic(&store_file(), &serde_json::to_vec(list)?).context("không ghi được player-search-history.json")
}

/// Loads the list, lets `change` edit it, saves, and returns the new list: all under one process-wide
/// lock, so two concurrent updates never lose each other's change.
pub fn update_history(change: impl FnOnce(&mut Vec<SearchHistoryEntry>)) -> Result<Vec<SearchHistoryEntry>> {
    let _guard = HISTORY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut list = load_history();
    change(&mut list);
    save_history(&list)?;
    Ok(list)
}

/// Records `(region, riot_id)` as just viewed with its rank + profile icon (shown in the search
/// dropdown), saves; returns the new list.
pub fn record_search(region: &str, riot_id: &str, rank_text: &str, profile_icon_id: u32, now_ms: u64) -> Result<Vec<SearchHistoryEntry>> {
    update_history(|list| {
        record_view(list, region, riot_id, now_ms);
        if let Some(first) = list.first_mut().filter(|e| e.last_viewed_ms == now_ms) {
            first.rank_text = rank_text.trim().to_string();
            first.profile_icon_id = profile_icon_id;
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_moves_to_front_and_dedupes_case_insensitively() {
        let mut list = Vec::new();
        record_view(&mut list, "vn2", "Alpha#VN2", 1);
        record_view(&mut list, "VN2", "Beta#1", 2);
        record_view(&mut list, "VN2", " alpha#vn2 ", 3);
        let ids: Vec<_> = list.iter().map(|e| e.riot_id.as_str()).collect();
        assert_eq!(ids, ["alpha#vn2", "Beta#1"]);
        assert_eq!(list[0].region, "VN2");
        assert_eq!(list[0].last_viewed_ms, 3);
    }

    #[test]
    fn same_name_on_other_region_is_distinct() {
        let mut list = Vec::new();
        record_view(&mut list, "VN2", "A#1", 1);
        record_view(&mut list, "KR", "A#1", 2);
        assert_eq!(list.len(), 2);
    }

    #[test]
    fn capped_and_blank_ignored() {
        let mut list = Vec::new();
        for i in 0..30u64 {
            record_view(&mut list, "VN2", &format!("P{i}#1"), i);
        }
        record_view(&mut list, "VN2", "  ", 99);
        assert_eq!(list.len(), MAX_HISTORY);
        assert_eq!(list[0].riot_id, "P29#1");
    }

    #[test]
    fn remove_one_entry() {
        let mut list = Vec::new();
        record_view(&mut list, "VN2", "A#1", 1);
        record_view(&mut list, "VN2", "B#1", 2);
        assert!(remove_entry(&mut list, "vn2", "a#1"));
        assert!(!remove_entry(&mut list, "vn2", "a#1"));
        assert_eq!(list.len(), 1);
    }

    #[test]
    fn concurrent_updates_do_not_lose_entries_and_leave_valid_json() {
        let dir = std::env::temp_dir().join(format!("tftc-history-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // SAFETY: only this test of the lib test binary sets the cache dir.
        unsafe { std::env::set_var("TFT_CACHE_DIR", &dir) };
        std::thread::scope(|s| {
            for t in 0..4u64 {
                s.spawn(move || {
                    for i in 0..5u64 {
                        record_search("VN2", &format!("P{t}x{i}#1"), "", 0, 1 + t * 10 + i).unwrap();
                    }
                });
            }
        });
        let list = load_history();
        assert_eq!(list.len(), 20, "all 20 distinct records survive");
        let text = std::fs::read_to_string(store_file()).unwrap();
        assert!(serde_json::from_str::<Vec<SearchHistoryEntry>>(&text).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn lenient_parse_skips_bad_entries() {
        let json = r#"[{"region":"VN2","riot_id":"A#1","last_viewed_ms":5},{"nope":1},{"region":"VN2","riot_id":"a#1","last_viewed_ms":9},{"region":"KR","riot_id":" ","last_viewed_ms":1}]"#;
        let list = parse_history(json);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].last_viewed_ms, 9);
        assert!(parse_history("garbage").is_empty());
        assert!(parse_history("{}").is_empty());
    }
}
