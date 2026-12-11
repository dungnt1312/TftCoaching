//! Icons shipped with a release: the zip carries an `icons\<kind>\<stem>.png` folder next to the
//! exe (filled by the release workflow with `examples/prefetch_icons.rs`). On a fresh install the
//! wanted icons are copied from there into the cache, so the first start shows real icons at once
//! instead of letter placeholders while ~650 icons download. Icons of a newer patch than the
//! bundle are still downloaded as usual.

use crate::icon_cache::{IconKind, icon_path};
use std::path::{Path, PathBuf};

/// `<exe dir>\icons`, when the running build has one (release zips do, dev builds do not).
fn bundle_dir() -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.join("icons");
    dir.is_dir().then_some(dir)
}

/// Copies the wanted icons that the cache lacks but the bundle has. Returns how many were copied.
/// Only `wanted` icons are copied, so an older bundle never leaves unused files in the cache.
pub fn seed_from_bundle(wanted: &[(IconKind, String)]) -> usize {
    match bundle_dir() {
        Some(dir) => seed_from(&dir, wanted),
        None => 0,
    }
}

/// `seed_from_bundle` with an explicit bundle folder (tests).
pub fn seed_from(bundle: &Path, wanted: &[(IconKind, String)]) -> usize {
    let mut copied = 0;
    for (kind, stem) in wanted {
        let target = icon_path(*kind, stem);
        if target.exists() {
            continue;
        }
        let Some(folder) = target.parent().and_then(|p| p.file_name()) else { continue };
        let source = bundle.join(folder).join(format!("{stem}.png"));
        if !source.is_file() {
            continue;
        }
        if let Some(parent) = target.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if std::fs::copy(&source, &target).is_ok() {
            copied += 1;
        }
    }
    copied
}
