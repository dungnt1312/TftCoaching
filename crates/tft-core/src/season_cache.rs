//! Season housekeeping. Each TFT season (set) replaces the previous one and nothing of the old
//! season is worth keeping, so:
//! - the current set name (from MetaTFT's comps data, never hardcoded) is remembered in
//!   `current_set.txt`; when a different set shows up, the old season's icons and every cached
//!   API response are deleted before the new season's data is stored;
//! - independently, cached responses unused for `HTTP_CACHE_MAX_AGE_MS` are pruned (old filters,
//!   players looked up once, comp details of comps that left the meta).

use crate::http_json_cache;
use crate::meta_cache_store::cache_dir;
use std::sync::Once;

/// Cached API responses older than this are deleted.
pub const HTTP_CACHE_MAX_AGE_MS: u64 = 14 * 24 * 60 * 60 * 1000;

fn current_set_file() -> std::path::PathBuf {
    cache_dir().join("current_set.txt")
}

/// Call with the set name of freshly downloaded data. Returns true when a season change was
/// detected and the previous season's caches were removed.
pub fn on_set_seen(set_name: &str) -> bool {
    let set_name = set_name.trim();
    if set_name.is_empty() {
        return false;
    }
    let previous = std::fs::read_to_string(current_set_file()).ok().map(|s| s.trim().to_string());
    if previous.as_deref() == Some(set_name) {
        return false;
    }
    let changed = previous.is_some();
    if changed {
        // Only our own cache folders; the meta snapshot is overwritten by the caller.
        for dir in ["icons", "http"] {
            let _ = std::fs::remove_dir_all(cache_dir().join(dir));
        }
        // The picture caches memoize "file present": drop that, the files are gone now.
        crate::profile_icon_cache::forget_disk_state();
        crate::rank_emblem_cache::forget_disk_state();
        crate::previous_patch_snapshot_store::forget_previous_patch();
        eprintln!("Mùa mới {set_name}: đã xoá dữ liệu mùa cũ {}", previous.unwrap_or_default());
    }
    let _ = std::fs::create_dir_all(cache_dir());
    let _ = std::fs::write(current_set_file(), set_name);
    changed
}

/// Prunes stale cached responses once per process run.
pub fn prune_once() {
    static PRUNE: Once = Once::new();
    PRUNE.call_once(|| {
        let removed = http_json_cache::prune_older_than(HTTP_CACHE_MAX_AGE_MS);
        if removed > 0 {
            eprintln!("Đã dọn {removed} mục cache cũ");
        }
    });
}
