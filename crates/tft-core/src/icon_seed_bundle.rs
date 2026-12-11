//! First-start icon seed, so a fresh install shows real icons at once instead of letter
//! placeholders while ~650 icons download. Two sources, in order:
//! 1. an `icons\<kind>\<stem>.png` folder next to the exe (filled from `examples/prefetch_icons.rs`);
//! 2. the pack embedded in a portable release exe (built by `tft-app/build.rs` when
//!    `TFT_ICON_SEED_DIR` is set; format below).
//!
//! Only the wanted icons (current snapshot) that the cache lacks are written, so an older seed
//! never leaves unused files and never overwrites a cached icon. Icons of a newer patch than the
//! seed are still downloaded as usual.
//!
//! Pack format (must match `tft-app/build.rs`): `PACK_MAGIC`, then per icon
//! `u16 LE name len, name ("champions/<stem>.png"), u32 LE data len, data`. Uncompressed: PNGs are
//! already compressed.

use crate::icon_cache::{IconKind, icon_path};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const PACK_MAGIC: &[u8] = b"TFTICON1";

/// `<exe dir>\icons`, when the running build has one (zip releases do, dev builds do not).
fn bundle_dir() -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.join("icons");
    dir.is_dir().then_some(dir)
}

/// Seeds the cache from the folder next to the exe, then from `embedded` (the exe's pack, if any).
/// Returns how many icons were written.
pub fn seed_from_bundle(wanted: &[(IconKind, String)], embedded: Option<&[u8]>) -> usize {
    let mut written = bundle_dir().map_or(0, |dir| seed_from(&dir, wanted));
    if let Some(pack) = embedded {
        written += seed_from_pack(pack, wanted);
    }
    written
}

/// Copies wanted icons the cache lacks from a bundle folder.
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

/// Writes wanted icons the cache lacks from a pack. Entries with a strange name (not
/// `<known folder>/<plain stem>.png`), unwanted entries and a malformed tail are skipped.
pub fn seed_from_pack(pack: &[u8], wanted: &[(IconKind, String)]) -> usize {
    // Entry name → target path. Targets come from `icon_path` of wanted icons only, so a pack name
    // can never choose where a file is written.
    let targets: HashMap<String, PathBuf> = wanted
        .iter()
        .filter_map(|(kind, stem)| {
            let path = icon_path(*kind, stem);
            let folder = path.parent()?.file_name()?.to_str()?.to_string();
            Some((format!("{folder}/{stem}.png"), path))
        })
        .collect();
    let mut written = 0;
    for (name, data) in pack_entries(pack) {
        if !is_plain_entry_name(name) {
            continue;
        }
        let Some(target) = targets.get(name) else { continue };
        if target.exists() || !data.starts_with(&[0x89, b'P', b'N', b'G']) {
            continue;
        }
        if let Some(parent) = target.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let tmp = target.with_extension("png.tmp");
        if std::fs::write(&tmp, data).is_ok() && std::fs::rename(&tmp, target).is_ok() {
            written += 1;
        }
    }
    written
}

/// `champions/<stem>.png` with a known folder and a stem of `[A-Za-z0-9_.-]` without `..`.
fn is_plain_entry_name(name: &str) -> bool {
    let Some((folder, file)) = name.split_once('/') else { return false };
    let Some(stem) = file.strip_suffix(".png") else { return false };
    matches!(folder, "champions" | "items" | "traits" | "augments")
        && !stem.is_empty()
        && !stem.contains("..")
        && stem.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

/// The pack's `(name, data)` entries; stops at the first malformed one (or a bad magic).
fn pack_entries(pack: &[u8]) -> Vec<(&str, &[u8])> {
    let mut out = Vec::new();
    let Some(mut rest) = pack.strip_prefix(PACK_MAGIC) else { return out };
    loop {
        let Some((len, tail)) = rest.split_first_chunk::<2>() else { break };
        let name_len = u16::from_le_bytes(*len) as usize;
        let Some((name, tail)) = tail.split_at_checked(name_len) else { break };
        let Ok(name) = std::str::from_utf8(name) else { break };
        let Some((len, tail)) = tail.split_first_chunk::<4>() else { break };
        let Some((data, tail)) = tail.split_at_checked(u32::from_le_bytes(*len) as usize) else { break };
        out.push((name, data));
        rest = tail;
    }
    out
}
