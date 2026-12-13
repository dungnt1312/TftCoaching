//! Rank emblem images of the "Người chơi" page, downloaded once into
//! `<cache>/icons/ranks/` and rendered from disk (same idea as `icon_cache`): a big 500x500 emblem
//! with wings (CommunityDragon) and a small 80x80 one (MetaTFT CDN) per tier. The UI never waits
//! on the network: it asks `emblem_file` (a disk check) and falls back to a coloured badge until a
//! background `download_emblems` has saved the file. Tiers the server does not have are remembered
//! for a week (negative cache).

use crate::http_body_limit::{MAX_PICTURE_BYTES, read_body_capped};
use crate::meta_cache_store::cache_dir;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Rank tiers that have an emblem, lowest first (lower-case = file name).
pub const TIERS: [&str; 10] = ["iron", "bronze", "silver", "gold", "platinum", "emerald", "diamond", "master", "grandmaster", "challenger"];
const BIG_URL: &str = "https://raw.communitydragon.org/latest/plugins/rcp-fe-lol-shared-components/global/default";
const SMALL_URL: &str = "https://cdn.metatft.com/file/metatft/ranks";
/// A tier image the server answered "not found" for is not asked again for a week.
const MISSING_RETRY_MS: u64 = 7 * 24 * 60 * 60 * 1000;

/// After a transient failure (429/403/5xx/network/non-PNG) the same emblem is retried only after this.
const FAILED_BACKOFF: Duration = Duration::from_secs(10 * 60);
/// A file seen absent is re-checked on disk at most this often (the UI asks every frame).
const ABSENT_RECHECK: Duration = Duration::from_secs(2);

/// In-memory view of the emblem files, so per-frame lookups do not touch the disk.
#[derive(Default)]
struct EmblemMemo {
    present: HashSet<(String, EmblemSize)>,
    absent_checked: HashMap<(String, EmblemSize), Instant>,
    /// "size/tier" → when the last transient failure happened (per run).
    failed: HashMap<String, Instant>,
}

static MEMO: Mutex<Option<EmblemMemo>> = Mutex::new(None);
/// Serializes the read-modify-write of `missing.json`.
static MISSING_LOCK: Mutex<()> = Mutex::new(());

fn with_memo<T>(f: impl FnOnce(&mut EmblemMemo) -> T) -> T {
    let mut guard = MEMO.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(EmblemMemo::default))
}

/// Forgets what is known about the files on disk (the season wipe deleted `icons/`), so emblems
/// are checked and downloaded again instead of being assumed present.
pub fn forget_disk_state() {
    with_memo(|m| *m = EmblemMemo::default());
}

/// Disk existence of an emblem, memoized (present forever, absent for `ABSENT_RECHECK`).
fn emblem_exists(tier: &str, size: EmblemSize) -> bool {
    let key = (tier.to_string(), size);
    let cached = with_memo(|m| {
        if m.present.contains(&key) {
            Some(true)
        } else if m.absent_checked.get(&key).is_some_and(|t| t.elapsed() < ABSENT_RECHECK) {
            Some(false)
        } else {
            None
        }
    });
    if let Some(known) = cached {
        return known;
    }
    let exists = emblem_path(tier, size).exists();
    with_memo(|m| {
        if exists {
            m.present.insert(key);
        } else {
            m.absent_checked.insert(key, Instant::now());
        }
    });
    exists
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EmblemSize {
    /// 500x500 emblem with wings, for the profile card.
    Big,
    /// 80x80 flat emblem, for inline rank lines.
    Small,
}

impl EmblemSize {
    const ALL: [EmblemSize; 2] = [EmblemSize::Big, EmblemSize::Small];

    fn folder(self) -> &'static str {
        match self {
            EmblemSize::Big => "big",
            EmblemSize::Small => "small",
        }
    }

    fn url(self, tier: &str) -> String {
        match self {
            EmblemSize::Big => format!("{BIG_URL}/{tier}.png"),
            EmblemSize::Small => format!("{SMALL_URL}/{tier}.png"),
        }
    }
}

/// Tier of a rank text: "GOLD I 34 LP" → "gold"; empty / unknown / unranked → `None`.
pub fn tier_from_rank_text(text: &str) -> Option<&'static str> {
    let word = text.split_whitespace().next()?.to_lowercase();
    TIERS.iter().copied().find(|t| *t == word)
}

fn ranks_dir() -> PathBuf {
    cache_dir().join("icons").join("ranks")
}

/// Where the emblem of `tier` lives on disk (it may not be downloaded yet).
pub fn emblem_path(tier: &str, size: EmblemSize) -> PathBuf {
    ranks_dir().join(size.folder()).join(format!("{tier}.png"))
}

/// The emblem file when it is already on disk, else `None` (show the placeholder badge).
pub fn emblem_file(tier: &str, size: EmblemSize) -> Option<PathBuf> {
    TIERS.contains(&tier).then(|| emblem_path(tier, size)).filter(|_| emblem_exists(tier, size))
}

fn missing_file() -> PathBuf {
    ranks_dir().join("missing.json")
}

/// "size/tier" → when the server last said it has no such image.
fn load_missing() -> HashMap<String, u64> {
    std::fs::read(missing_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

enum Fetch {
    Saved,
    NotFound,
    /// Network/disk problem: retried next time.
    Failed,
}

/// Downloads the big + small emblem of `tier` unless already on disk (blocking: call from a
/// background thread). Returns how many files were added.
pub fn download_emblems(tier: &str) -> usize {
    if !TIERS.contains(&tier) {
        return 0;
    }
    let now = crate::metatft_client::now_ms();
    let missing = load_missing();
    let wanted: Vec<EmblemSize> = EmblemSize::ALL
        .into_iter()
        .filter(|s| !emblem_exists(tier, *s))
        .filter(|s| missing.get(&format!("{}/{tier}", s.folder())).is_none_or(|t| now.saturating_sub(*t) > MISSING_RETRY_MS))
        .filter(|s| !with_memo(|m| m.failed.get(&format!("{}/{tier}", s.folder())).is_some_and(|t| t.elapsed() < FAILED_BACKOFF)))
        .collect();
    if wanted.is_empty() {
        return 0;
    }
    let Ok(client) = crate::metatft_client::http_client() else { return 0 };
    let mut added = 0;
    for size in wanted {
        let key = format!("{}/{tier}", size.folder());
        match fetch_one(&client, size, tier) {
            Fetch::Saved => {
                added += 1;
                with_memo(|m| {
                    m.present.insert((tier.to_string(), size));
                });
            }
            Fetch::NotFound => mark_missing(&key, now),
            Fetch::Failed => with_memo(|m| {
                m.failed.insert(key, Instant::now());
            }),
        }
    }
    added
}

/// Records a definite "not found" in `missing.json` (re-read under the lock so concurrent
/// downloads do not drop each other's entries).
fn mark_missing(key: &str, now: u64) {
    let _guard = MISSING_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut missing = load_missing();
    missing.insert(key.to_string(), now);
    if let Ok(bytes) = serde_json::to_vec(&missing) {
        let _ = std::fs::create_dir_all(ranks_dir());
        let _ = std::fs::write(missing_file(), bytes);
    }
}

fn fetch_one(client: &reqwest::blocking::Client, size: EmblemSize, tier: &str) -> Fetch {
    let Ok(response) = client.get(size.url(tier)).header("Accept", "image/png").send() else { return Fetch::Failed };
    let status = response.status();
    // Only a definite "gone" is remembered for a week; 429/403/5xx etc. are retried later.
    if status == reqwest::StatusCode::NOT_FOUND || status == reqwest::StatusCode::GONE {
        return Fetch::NotFound;
    }
    if !status.is_success() {
        return Fetch::Failed;
    }
    let Ok(bytes) = read_body_capped(response, MAX_PICTURE_BYTES) else { return Fetch::Failed };
    // Only keep real PNGs (some errors come back as text).
    if !bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        return Fetch::Failed;
    }
    let path = emblem_path(tier, size);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let tmp = path.with_extension("png.tmp");
    if std::fs::write(&tmp, &bytes).is_ok() && std::fs::rename(&tmp, &path).is_ok() { Fetch::Saved } else { Fetch::Failed }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tier_from_text() {
        assert_eq!(tier_from_rank_text("GOLD I 34 LP"), Some("gold"));
        assert_eq!(tier_from_rank_text("Grandmaster I 600 LP"), Some("grandmaster"));
        assert_eq!(tier_from_rank_text("CHALLENGER"), Some("challenger"));
        assert_eq!(tier_from_rank_text(""), None);
        assert_eq!(tier_from_rank_text("Vàng I"), None);
    }

    #[test]
    fn paths_split_by_size_and_unknown_tier_has_no_file() {
        let big = emblem_path("gold", EmblemSize::Big);
        let small = emblem_path("gold", EmblemSize::Small);
        assert!(big.ends_with("icons/ranks/big/gold.png") || big.ends_with("icons\\ranks\\big\\gold.png"));
        assert_ne!(big, small);
        assert_eq!(emblem_file("../evil", EmblemSize::Big), None);
        assert_eq!(download_emblems("../evil"), 0);
    }

    #[test]
    fn urls_match_the_sources() {
        assert_eq!(EmblemSize::Small.url("gold"), "https://cdn.metatft.com/file/metatft/ranks/gold.png");
        assert!(EmblemSize::Big.url("gold").starts_with("https://raw.communitydragon.org/"));
    }
}
