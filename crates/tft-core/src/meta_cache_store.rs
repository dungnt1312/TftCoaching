//! On-disk cache of the last meta refresh: `%APPDATA%\TftCoaching\meta-cache.json`.
//! The app shows the cache immediately and only refetches when it is older than `MAX_AGE_MS`
//! (or on the user's explicit refresh), so MetaTFT is hit at most a few times a day.

use crate::meta_snapshot::{MetaSnapshot, SNAPSHOT_FORMAT_VERSION};
use crate::meta_stats_filter::StatsFilter;
use anyhow::{Context, Result};
use std::path::PathBuf;

/// Refresh the meta at most once every 3 hours on its own.
pub const MAX_AGE_MS: u64 = 3 * 60 * 60 * 1000;

/// `%APPDATA%\TftCoaching`; `TFT_CACHE_DIR` overrides it (tests).
pub fn cache_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("TFT_CACHE_DIR") {
        return PathBuf::from(dir);
    }
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("TftCoaching");
    migrate_legacy_dir_once(&base, &dir);
    dir
}

/// The app was called "TFT Comp Helper" and kept its data in `%APPDATA%\TftCompHelper`. Move that
/// folder to the new name once (settings, chats, caches survive the rename). Best-effort: on any
/// failure the app simply starts with an empty data folder.
fn migrate_legacy_dir_once(base: &std::path::Path, dir: &std::path::Path) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let legacy = base.join("TftCompHelper");
        if !dir.exists() && legacy.is_dir() {
            let _ = std::fs::rename(&legacy, dir);
        }
    });
}

fn cache_file() -> PathBuf {
    cache_dir().join("meta-cache.json")
}

/// The cached snapshot, or `None` when missing/corrupt (a corrupt cache is just refetched).
pub fn load_cached() -> Option<MetaSnapshot> {
    let text = std::fs::read_to_string(cache_file()).ok()?;
    serde_json::from_str::<MetaSnapshot>(&text).ok().filter(|s| s.format_version == SNAPSHOT_FORMAT_VERSION)
}

pub fn save_cached(snapshot: &MetaSnapshot) -> Result<()> {
    let dir = cache_dir();
    std::fs::create_dir_all(&dir).with_context(|| format!("không tạo được {}", dir.display()))?;
    let tmp = dir.join("meta-cache.json.tmp");
    std::fs::write(&tmp, serde_json::to_vec(snapshot)?).context("không ghi được cache")?;
    std::fs::rename(&tmp, cache_file()).context("không ghi được cache")?;
    Ok(())
}

/// Too old, or computed for another rank/day filter.
pub fn is_stale(snapshot: &MetaSnapshot, filter: &StatsFilter, now_ms: u64) -> bool {
    snapshot.filter != *filter || now_ms.saturating_sub(snapshot.fetched_at_ms) > MAX_AGE_MS
}
