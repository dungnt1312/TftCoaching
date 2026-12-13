//! On-disk cache of the last meta refresh: `%APPDATA%\TftCoaching\meta-cache.json`.
//! The app shows the cache immediately and only refetches when it is older than `MAX_AGE_MS`
//! (or on the user's explicit refresh), so MetaTFT is hit at most a few times a day.

use crate::meta_snapshot::{MetaSnapshot, SNAPSHOT_FORMAT_VERSION};
use crate::meta_stats_filter::StatsFilter;
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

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

/// Makes every temp file name unique per writer (concurrent writers target the same file).
static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Unique sibling temp path (`<name>.<pid>.<seq>.tmp`) so two writers never share a temp file.
pub fn unique_tmp(path: &Path) -> PathBuf {
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    path.with_file_name(format!("{name}.{}.{seq}.tmp", std::process::id()))
}

/// Writes `bytes` to a unique temp file next to `path`, then renames it over `path`: readers see
/// the old or the new content, never a half-written file. The temp file is removed on failure.
pub fn write_file_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = unique_tmp(path);
    let result = std::fs::write(&tmp, bytes).and_then(|()| std::fs::rename(&tmp, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// Too old, or computed for another rank/day filter.
pub fn is_stale(snapshot: &MetaSnapshot, filter: &StatsFilter, now_ms: u64) -> bool {
    snapshot.filter != *filter || now_ms.saturating_sub(snapshot.fetched_at_ms) > MAX_AGE_MS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tftc-atomic-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn temp_names_are_unique_per_writer() {
        let p = Path::new("icons/champions/ahri.png");
        let (a, b) = (unique_tmp(p), unique_tmp(p));
        assert_ne!(a, b);
        assert_eq!(a.parent(), p.parent());
        assert!(a.to_string_lossy().ends_with(".tmp"));
    }

    #[test]
    fn atomic_write_replaces_content_and_leaves_no_temp_file() {
        let dir = scratch_dir("replace");
        let file = dir.join("settings.json");
        write_file_atomic(&file, b"first").unwrap();
        write_file_atomic(&file, b"second").unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"second");
        let names: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(names.len(), 1, "{names:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn atomic_write_failure_keeps_the_target_and_cleans_up() {
        let dir = scratch_dir("fail");
        // The target is a non-empty directory, so the final rename fails.
        let target = dir.join("target");
        std::fs::create_dir_all(target.join("child")).unwrap();
        assert!(write_file_atomic(&target, b"x").is_err());
        assert!(target.is_dir());
        let leftovers = std::fs::read_dir(&dir).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".tmp")).count();
        assert_eq!(leftovers, 0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
