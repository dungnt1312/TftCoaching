//! Keeps one snapshot of the previous patch of the same season on disk
//! (`meta-previous-patch.json`), because MetaTFT's API ignores an older `patch=` parameter.
//! The refresh path calls `remember_previous_patch(new)` right before `save_cached(new)`: while
//! the cache still holds the old patch, that snapshot is rotated into the previous-patch file.

use crate::meta_cache_store::{cache_dir, load_cached};
use crate::meta_snapshot::{MetaSnapshot, SNAPSHOT_FORMAT_VERSION};
use anyhow::{Context, Result};
use std::path::PathBuf;

fn previous_file() -> PathBuf {
    cache_dir().join("meta-previous-patch.json")
}

/// Rotates the cached snapshot into the previous-patch file when `new` is a newer patch of the
/// same set; a new set deletes it. Best effort: errors are logged, never returned.
pub fn remember_previous_patch(new: &MetaSnapshot) {
    let Some(cached) = load_cached() else { return };
    if cached.set_name.is_empty() || new.set_name.is_empty() {
        return;
    }
    let outcome = if cached.set_name != new.set_name {
        // New season: last season's patch is meaningless for comparison.
        match std::fs::remove_file(previous_file()) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    } else if !cached.patch.is_empty() && !new.patch.is_empty() && cached.patch != new.patch && is_newer_patch(&new.patch, &cached.patch) {
        write_atomic(&cached)
    } else {
        Ok(())
    };
    if let Err(err) = outcome {
        eprintln!("previous patch snapshot: {err:#}");
    }
}

/// "19.1b" -> (19, 1, 'b'); a missing letter sorts first. `None` when not of that shape.
fn parse_patch(patch: &str) -> Option<(u32, u32, char)> {
    let (major, rest) = patch.trim().split_once('.')?;
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    let (minor, suffix) = rest.split_at(digits);
    let mut letters = suffix.chars();
    let letter = letters.next().unwrap_or('\0');
    (letters.next().is_none() && (letter == '\0' || letter.is_ascii_alphabetic()))
        .then_some((major.parse().ok()?, minor.parse().ok()?, letter.to_ascii_lowercase()))
}

/// True when `new` is a later patch than `cached`. If either cannot be parsed the order is
/// unknown, so they count as different and the cache is rotated.
fn is_newer_patch(new: &str, cached: &str) -> bool {
    match (parse_patch(new), parse_patch(cached)) {
        (Some(n), Some(c)) => n > c,
        _ => true,
    }
}

/// Deletes the previous-patch file (new season detected by `season_cache`). Best effort.
pub fn forget_previous_patch() {
    let _ = std::fs::remove_file(previous_file());
}

fn write_atomic(snapshot: &MetaSnapshot) -> Result<()> {
    let dir = cache_dir();
    std::fs::create_dir_all(&dir).with_context(|| format!("không tạo được {}", dir.display()))?;
    let tmp = dir.join("meta-previous-patch.json.tmp");
    std::fs::write(&tmp, serde_json::to_vec(snapshot)?).context("không ghi được patch trước")?;
    std::fs::rename(&tmp, previous_file()).context("không ghi được patch trước")?;
    Ok(())
}

/// The stored previous patch, if it is a readable snapshot of the same set and a different patch
/// than `current`.
pub fn load_previous_patch(current: &MetaSnapshot) -> Option<MetaSnapshot> {
    let text = std::fs::read_to_string(previous_file()).ok()?;
    let previous = serde_json::from_str::<MetaSnapshot>(&text).ok()?;
    let usable = previous.format_version == SNAPSHOT_FORMAT_VERSION
        && previous.set_name == current.set_name
        && previous.patch != current.patch;
    usable.then_some(previous)
}
