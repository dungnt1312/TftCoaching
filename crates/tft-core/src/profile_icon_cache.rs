//! League profile icons (the round picture MetaTFT shows in the profile card and in its search
//! suggestions), downloaded once from MetaTFT's CDN into `<cache>/icons/profile/<id>.png` and
//! rendered from disk. The UI never waits on the network: it asks `profile_icon_file` (a memoized
//! disk check) and shows a placeholder until a background `download_profile_icons` saved the file.
//! A failed download is not retried in the same run (icons are cosmetic).

use crate::meta_cache_store::cache_dir;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const CDN: &str = "https://cdn.metatft.com/file/metatft/profileicons";
/// A file seen absent is re-checked on disk at most this often (the UI asks every frame).
const ABSENT_RECHECK: Duration = Duration::from_secs(2);

#[derive(Default)]
struct IconMemo {
    present: HashSet<u32>,
    absent_checked: HashMap<u32, Instant>,
    /// Ids whose download failed this run (not asked again).
    failed: HashSet<u32>,
}

static MEMO: Mutex<Option<IconMemo>> = Mutex::new(None);

fn with_memo<T>(f: impl FnOnce(&mut IconMemo) -> T) -> T {
    let mut guard = MEMO.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(IconMemo::default))
}

/// MetaTFT CDN address of an icon.
pub fn profile_icon_url(id: u32) -> String {
    format!("{CDN}/profileicon{id}.png")
}

/// Where icon `id` lives on disk (it may not be downloaded yet).
pub fn profile_icon_path(id: u32) -> PathBuf {
    cache_dir().join("icons").join("profile").join(format!("{id}.png"))
}

/// The icon file when it is already on disk, else `None`. Id 0 (unknown) never has one.
pub fn profile_icon_file(id: u32) -> Option<PathBuf> {
    if id == 0 {
        return None;
    }
    let cached = with_memo(|m| {
        if m.present.contains(&id) {
            Some(true)
        } else if m.absent_checked.get(&id).is_some_and(|t| t.elapsed() < ABSENT_RECHECK) {
            Some(false)
        } else {
            None
        }
    });
    let exists = cached.unwrap_or_else(|| {
        let exists = profile_icon_path(id).exists();
        with_memo(|m| {
            if exists {
                m.present.insert(id);
            } else {
                m.absent_checked.insert(id, Instant::now());
            }
        });
        exists
    });
    exists.then(|| profile_icon_path(id))
}

/// Downloads the icons not on disk yet (blocking: call from a background thread). Returns how
/// many files were added.
pub fn download_profile_icons(ids: &[u32]) -> usize {
    let mut wanted: Vec<u32> = ids.iter().copied().filter(|&id| id != 0 && profile_icon_file(id).is_none()).collect();
    wanted.sort_unstable();
    wanted.dedup();
    wanted.retain(|id| !with_memo(|m| m.failed.contains(id)));
    if wanted.is_empty() {
        return 0;
    }
    let Ok(client) = crate::metatft_client::http_client() else { return 0 };
    let mut added = 0;
    for id in wanted {
        if fetch_one(&client, id) {
            added += 1;
            with_memo(|m| {
                m.present.insert(id);
            });
        } else {
            with_memo(|m| {
                m.failed.insert(id);
            });
        }
    }
    added
}

fn fetch_one(client: &reqwest::blocking::Client, id: u32) -> bool {
    let Ok(response) = client.get(profile_icon_url(id)).header("Accept", "image/png").send() else { return false };
    if !response.status().is_success() {
        return false;
    }
    let Ok(bytes) = response.bytes() else { return false };
    // Only keep real PNGs (some errors come back as text / html).
    if !bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        return false;
    }
    let path = profile_icon_path(id);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let tmp = path.with_extension("png.tmp");
    std::fs::write(&tmp, &bytes).is_ok() && std::fs::rename(&tmp, &path).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_and_path_follow_the_id() {
        assert_eq!(profile_icon_url(1625), "https://cdn.metatft.com/file/metatft/profileicons/profileicon1625.png");
        assert!(profile_icon_path(7).ends_with("icons/profile/7.png") || profile_icon_path(7).ends_with("icons\\profile\\7.png"));
    }

    #[test]
    fn unknown_id_has_no_file_and_no_download() {
        assert_eq!(profile_icon_file(0), None);
        assert_eq!(download_profile_icons(&[0, 0]), 0);
    }
}
