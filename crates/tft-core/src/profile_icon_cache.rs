//! Player pictures from MetaTFT's CDN, downloaded once and rendered from disk:
//! - League profile icons (profile card, search suggestions) → `<cache>/icons/profile/<id>.png`;
//! - little legend (tactician) portraits of the match rows → `<cache>/icons/tactician/<uuid>.png`.
//!
//! The UI never waits on the network: it asks `profile_icon_file` / `tactician_file` (a memoized
//! disk check) and shows a placeholder until a background `download_profile_icons` /
//! `download_tacticians` saved the file. A failed download is retried only after
//! `FAILED_BACKOFF` (pictures are cosmetic).

use crate::http_body_limit::{MAX_PICTURE_BYTES, read_body_capped};
use crate::meta_cache_store::cache_dir;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const CDN: &str = "https://cdn.metatft.com/file/metatft";
/// A file seen absent is re-checked on disk at most this often (the UI asks every frame).
const ABSENT_RECHECK: Duration = Duration::from_secs(2);
/// After a failed download (offline, timeout, 5xx, non-PNG) the same picture is retried only after this.
const FAILED_BACKOFF: Duration = Duration::from_secs(10 * 60);

/// One picture: (cache folder, file stem). Built only by `profile` / `tactician`, so the stem is
/// always safe as a file name.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct Picture {
    folder: &'static str,
    stem: String,
}

impl Picture {
    fn profile(id: u32) -> Option<Picture> {
        (id != 0).then(|| Picture { folder: "profile", stem: id.to_string() })
    }

    /// Tactician ids are UUIDs: only hex digits and '-' are accepted (no path tricks).
    fn tactician(uuid: &str) -> Option<Picture> {
        let uuid = uuid.trim().to_ascii_lowercase();
        let valid = (8..=64).contains(&uuid.len()) && uuid.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
        valid.then(|| Picture { folder: "tactician", stem: uuid })
    }

    fn url(&self) -> String {
        match self.folder {
            "profile" => format!("{CDN}/profileicons/profileicon{}.png", self.stem),
            _ => format!("{CDN}/tacticians/{}.png", self.stem),
        }
    }

    fn path(&self) -> PathBuf {
        cache_dir().join("icons").join(self.folder).join(format!("{}.png", self.stem))
    }
}

#[derive(Default)]
struct Memo {
    present: HashSet<Picture>,
    absent_checked: HashMap<Picture, Instant>,
    /// Pictures whose download failed → when (asked again only after `FAILED_BACKOFF`).
    failed: HashMap<Picture, Instant>,
}

/// Forgets what is known about the files on disk (the season wipe deleted `icons/`), so pictures
/// are checked and downloaded again instead of being assumed present.
pub fn forget_disk_state() {
    with_memo(|m| *m = Memo::default());
}

/// True while a failed picture is still inside its retry backoff.
fn in_backoff(failed: &HashMap<Picture, Instant>, pic: &Picture) -> bool {
    failed.get(pic).is_some_and(|t| t.elapsed() < FAILED_BACKOFF)
}

static MEMO: Mutex<Option<Memo>> = Mutex::new(None);

fn with_memo<T>(f: impl FnOnce(&mut Memo) -> T) -> T {
    let mut guard = MEMO.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(Memo::default))
}

/// MetaTFT CDN address of a profile icon.
pub fn profile_icon_url(id: u32) -> String {
    Picture { folder: "profile", stem: id.to_string() }.url()
}

/// Where profile icon `id` lives on disk (it may not be downloaded yet).
pub fn profile_icon_path(id: u32) -> PathBuf {
    Picture { folder: "profile", stem: id.to_string() }.path()
}

/// The profile icon file when it is already on disk, else `None`. Id 0 (unknown) never has one.
pub fn profile_icon_file(id: u32) -> Option<PathBuf> {
    Picture::profile(id).and_then(file_on_disk)
}

/// The tactician portrait file when it is already on disk, else `None` (also for a bad id).
pub fn tactician_file(uuid: &str) -> Option<PathBuf> {
    Picture::tactician(uuid).and_then(file_on_disk)
}

/// Downloads the profile icons not on disk yet (blocking: call from a background thread).
/// Returns how many files were added.
pub fn download_profile_icons(ids: &[u32]) -> usize {
    download(ids.iter().filter_map(|&id| Picture::profile(id)).collect())
}

/// Downloads the tactician portraits not on disk yet (blocking: background thread only).
pub fn download_tacticians(uuids: &[String]) -> usize {
    download(uuids.iter().filter_map(|u| Picture::tactician(u)).collect())
}

fn file_on_disk(pic: Picture) -> Option<PathBuf> {
    let cached = with_memo(|m| {
        if m.present.contains(&pic) {
            Some(true)
        } else if m.absent_checked.get(&pic).is_some_and(|t| t.elapsed() < ABSENT_RECHECK) {
            Some(false)
        } else {
            None
        }
    });
    let path = pic.path();
    let exists = cached.unwrap_or_else(|| {
        let exists = path.exists();
        with_memo(|m| {
            if exists {
                m.present.insert(pic);
            } else {
                m.absent_checked.insert(pic, Instant::now());
            }
        });
        exists
    });
    exists.then_some(path)
}

fn download(mut wanted: Vec<Picture>) -> usize {
    wanted.sort_by(|a, b| (a.folder, &a.stem).cmp(&(b.folder, &b.stem)));
    wanted.dedup();
    wanted.retain(|p| file_on_disk(p.clone()).is_none() && !with_memo(|m| in_backoff(&m.failed, p)));
    if wanted.is_empty() {
        return 0;
    }
    let Ok(client) = crate::metatft_client::http_client() else { return 0 };
    let mut added = 0;
    for pic in wanted {
        let ok = fetch_one(&client, &pic);
        with_memo(|m| {
            if ok {
                m.failed.remove(&pic);
                m.present.insert(pic);
            } else {
                m.failed.insert(pic, Instant::now());
            }
        });
        added += ok as usize;
    }
    added
}

fn fetch_one(client: &reqwest::blocking::Client, pic: &Picture) -> bool {
    let Ok(response) = client.get(pic.url()).header("Accept", "image/png").send() else { return false };
    if !response.status().is_success() {
        return false;
    }
    let Ok(bytes) = read_body_capped(response, MAX_PICTURE_BYTES) else { return false };
    // Only keep real PNGs (some errors come back as text / html).
    if !bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        return false;
    }
    let path = pic.path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    crate::meta_cache_store::write_file_atomic(&path, &bytes).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_and_path_follow_the_id() {
        assert_eq!(profile_icon_url(1625), "https://cdn.metatft.com/file/metatft/profileicons/profileicon1625.png");
        assert!(profile_icon_path(7).ends_with("icons/profile/7.png") || profile_icon_path(7).ends_with("icons\\profile\\7.png"));
        let t = Picture::tactician("5897AD9F-4665-4372-8f3e-6c878adb8918").unwrap();
        assert_eq!(t.url(), "https://cdn.metatft.com/file/metatft/tacticians/5897ad9f-4665-4372-8f3e-6c878adb8918.png");
    }

    #[test]
    fn failed_pictures_are_retried_only_after_the_backoff() {
        let pic = Picture::profile(5).unwrap();
        let mut failed = HashMap::new();
        assert!(!in_backoff(&failed, &pic));
        failed.insert(pic.clone(), Instant::now());
        assert!(in_backoff(&failed, &pic));
        if let Some(past) = Instant::now().checked_sub(FAILED_BACKOFF + Duration::from_secs(1)) {
            failed.insert(pic.clone(), past);
            assert!(!in_backoff(&failed, &pic));
        }
    }

    #[test]
    fn unknown_or_unsafe_ids_have_no_file_and_no_download() {
        assert_eq!(profile_icon_file(0), None);
        assert_eq!(download_profile_icons(&[0, 0]), 0);
        assert_eq!(tactician_file("../../evil"), None);
        assert_eq!(tactician_file(""), None);
        assert_eq!(download_tacticians(&["..\\x".to_string()]), 0);
    }
}
