//! Champion / item / trait / augment icons from MetaTFT's CDN, downloaded once into
//! `%APPDATA%\TftCoaching\icons\<kind>\<file>.png` (64px PNG) and rendered from disk, so the
//! UI never waits on the network. Missing icons are fetched in the background in parallel.

use crate::http_body_limit::{MAX_PICTURE_BYTES, read_body_capped};
use crate::meta_cache_store::{cache_dir, write_file_atomic};
use crate::meta_snapshot::MetaSnapshot;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Mutex;

const CDN: &str = "https://cdn.metatft.com/cdn-cgi/image/width=64,height=64,format=auto/https://cdn.metatft.com/file/metatft";
const DOWNLOAD_THREADS: usize = 16;
/// An icon the CDN answered "not found" for is not asked again for a week.
const MISSING_RETRY_MS: u64 = 7 * 24 * 60 * 60 * 1000;
/// Serializes the read-modify-write of `missing.json`.
static MISSING_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IconKind {
    Champion,
    Item,
    Trait,
    Augment,
}

impl IconKind {
    fn folder(self) -> &'static str {
        match self {
            IconKind::Champion => "champions",
            IconKind::Item => "items",
            IconKind::Trait => "traits",
            IconKind::Augment => "augments",
        }
    }
}

/// File stem for an entity id: champions/items use the lowercased id, traits their English slug,
/// augments their icon name. `None` when the snapshot has no icon for it.
pub fn icon_stem(snapshot: &MetaSnapshot, kind: IconKind, id: &str) -> Option<String> {
    let stem = match kind {
        IconKind::Champion | IconKind::Item => Some(id.to_lowercase()),
        IconKind::Trait => snapshot.traits.get(id).map(|t| t.icon_slug.clone()).filter(|s| !s.is_empty()),
        IconKind::Augment => snapshot.augments.get(id).map(|a| a.icon_file.clone()).filter(|s| !s.is_empty()),
    }?;
    // Names come from MetaTFT data and become file paths: refuse anything path-like.
    let safe = !stem.contains("..") && stem.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'));
    safe.then_some(stem)
}

pub fn icon_path(kind: IconKind, stem: &str) -> PathBuf {
    cache_dir().join("icons").join(kind.folder()).join(format!("{stem}.png"))
}

fn icon_url(kind: IconKind, stem: &str) -> String {
    format!("{CDN}/{}/{stem}.png", kind.folder())
}

/// Every icon the snapshot can show.
pub fn all_icons(snapshot: &MetaSnapshot) -> Vec<(IconKind, String)> {
    let mut out: HashSet<(IconKind, String)> = HashSet::new();
    let mut add = |kind, id: &str| {
        if let Some(stem) = icon_stem(snapshot, kind, id) {
            out.insert((kind, stem));
        }
    };
    for id in snapshot.units.keys() {
        add(IconKind::Champion, id);
    }
    for id in snapshot.items.keys() {
        add(IconKind::Item, id);
    }
    for id in snapshot.traits.keys() {
        add(IconKind::Trait, id);
    }
    for id in snapshot.augments.keys() {
        add(IconKind::Augment, id);
    }
    out.into_iter().collect()
}

fn missing_file() -> PathBuf {
    cache_dir().join("icons").join("missing.json")
}

fn missing_key(kind: IconKind, stem: &str) -> String {
    format!("{}/{stem}", kind.folder())
}

/// "kind/stem" → when the CDN last said it has no such icon.
fn load_missing() -> HashMap<String, u64> {
    std::fs::read(missing_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Downloads icons that are not on disk yet (blocking, parallel). Returns how many were added.
/// Icons the CDN does not have are remembered for a week instead of being re-requested every start.
pub fn download_missing(icons: &[(IconKind, String)]) -> usize {
    let now = crate::metatft_client::now_ms();
    let known_missing = load_missing();
    let missing: Vec<&(IconKind, String)> = icons
        .iter()
        .filter(|(k, s)| !icon_path(*k, s).exists())
        .filter(|(k, s)| known_missing.get(&missing_key(*k, s)).is_none_or(|t| now.saturating_sub(*t) > MISSING_RETRY_MS))
        .collect();
    if missing.is_empty() {
        return 0;
    }
    let not_found = Mutex::new(Vec::new());
    let Ok(client) = crate::metatft_client::http_client() else { return 0 };
    let queue = Mutex::new(missing.into_iter());
    let added = Mutex::new(0usize);
    std::thread::scope(|s| {
        for _ in 0..DOWNLOAD_THREADS {
            s.spawn(|| {
                loop {
                    let Some((kind, stem)) = queue.lock().ok().and_then(|mut q| q.next()) else { break };
                    match fetch_one(&client, *kind, stem) {
                        Fetch::Saved => {
                            if let Ok(mut n) = added.lock() {
                                *n += 1;
                            }
                        }
                        Fetch::NotFound => {
                            if let Ok(mut v) = not_found.lock() {
                                v.push(missing_key(*kind, stem));
                            }
                        }
                        Fetch::Failed => {}
                    }
                }
            });
        }
    });
    let not_found = not_found.into_inner().unwrap_or_default();
    if !not_found.is_empty() {
        // Re-read under the lock so a concurrent load does not lose its entries.
        let _guard = MISSING_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut known_missing = load_missing();
        known_missing.extend(not_found.into_iter().map(|k| (k, now)));
        if let Ok(bytes) = serde_json::to_vec(&known_missing) {
            let _ = std::fs::create_dir_all(cache_dir().join("icons"));
            let _ = write_file_atomic(&missing_file(), &bytes);
        }
    }
    added.into_inner().unwrap_or(0)
}

enum Fetch {
    Saved,
    /// The CDN has no such icon (remembered).
    NotFound,
    /// Network/disk problem: retried next time.
    Failed,
}

/// Only a definite "gone" (404/410) is remembered for a week; 429/403/5xx/other are transient.
fn classify_status(status: reqwest::StatusCode) -> Option<Fetch> {
    if status == reqwest::StatusCode::NOT_FOUND || status == reqwest::StatusCode::GONE {
        Some(Fetch::NotFound)
    } else if !status.is_success() {
        Some(Fetch::Failed)
    } else {
        None
    }
}

fn fetch_one(client: &reqwest::blocking::Client, kind: IconKind, stem: &str) -> Fetch {
    let Ok(response) = client.get(icon_url(kind, stem)).header("Accept", "image/png").send() else { return Fetch::Failed };
    if let Some(done) = classify_status(response.status()) {
        return done;
    }
    let Ok(bytes) = read_body_capped(response, MAX_PICTURE_BYTES) else { return Fetch::Failed };
    // Only keep real PNGs; a text/HTML 200 (proxy, WAF) is transient, not "missing".
    if !bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        return Fetch::Failed;
    }
    let path = icon_path(kind, stem);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if write_file_atomic(&path, &bytes).is_ok() { Fetch::Saved } else { Fetch::Failed }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::StatusCode;

    #[test]
    fn only_404_and_410_are_remembered_as_missing() {
        assert!(matches!(classify_status(StatusCode::NOT_FOUND), Some(Fetch::NotFound)));
        assert!(matches!(classify_status(StatusCode::GONE), Some(Fetch::NotFound)));
        for code in [StatusCode::TOO_MANY_REQUESTS, StatusCode::FORBIDDEN, StatusCode::BAD_REQUEST, StatusCode::BAD_GATEWAY] {
            assert!(matches!(classify_status(code), Some(Fetch::Failed)), "{code}");
        }
        assert!(classify_status(StatusCode::OK).is_none());
    }
}
