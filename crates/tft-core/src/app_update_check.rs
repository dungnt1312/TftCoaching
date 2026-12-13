//! Self-update, part 1: is there a newer release? Asks GitHub's "latest release" API (no token,
//! generic User-Agent) at most once every `CHECK_EVERY_MS`, compares its tag with the running
//! version (semver, `v` prefix optional) and picks the `*-portable.exe` asset plus its `.sha256`.
//! The last check time, the auto-check switch and a dismissed version live in
//! `%APPDATA%\TftCoaching\update-state.json`, with the ETag of an "up to date" answer (sent as
//! `If-None-Match`; a 304 costs no API quota). Installing is `app_update_install`.

use crate::meta_cache_store::cache_dir;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::time::Duration;

pub const LATEST_RELEASE_URL: &str = "https://api.github.com/repos/dungnt1312/TftCoaching/releases/latest";
/// Automatic checks: at most one per 6 hours (the button in Cài đặt always checks).
pub const CHECK_EVERY_MS: u64 = 6 * 60 * 60 * 1000;
/// After a failed automatic check (offline, rate limit) the next one is due in 15 minutes.
pub const RETRY_AFTER_ERROR_MS: u64 = 15 * 60 * 1000;
/// Minimum gap between two manual "Kiểm tra ngay" checks.
pub const MANUAL_CHECK_MIN_GAP_MS: u64 = 60 * 1000;
const USER_AGENT: &str = "TftCoaching-updater";

/// `major.minor.patch` of a tag like `v1.2.3` / `1.2.3` (a `-pre` / `+build` suffix is ignored).
pub fn parse_version(tag: &str) -> Option<(u64, u64, u64)> {
    let core = tag.trim().trim_start_matches(['v', 'V']);
    let core = core.split(['-', '+']).next()?;
    let mut parts = core.split('.').map(|p| p.parse::<u64>().ok());
    let version = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(version)
}

/// The tag carries a pre-release suffix (`v0.3.0-rc.1`): never offered to users.
pub fn is_prerelease(tag: &str) -> bool {
    tag.trim().trim_start_matches(['v', 'V']).split('+').next().is_some_and(|core| core.contains('-'))
}

/// `remote` is a strictly newer version than `current`; an unparsable tag is never newer.
pub fn is_newer(remote: &str, current: &str) -> bool {
    matches!((parse_version(remote), parse_version(current)), (Some(r), Some(c)) if r > c)
}

#[derive(Debug, Clone, Deserialize)]
pub struct GhRelease {
    pub tag_name: String,
    #[serde(default)]
    pub html_url: String,
    #[serde(default)]
    pub assets: Vec<GhAsset>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GhAsset {
    pub name: String,
    pub browser_download_url: String,
    #[serde(default)]
    pub size: u64,
}

/// A newer release that can be installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    /// Version without the `v`, e.g. `0.3.0`.
    pub version: String,
    /// Release page (notes).
    pub notes_url: String,
    pub exe_name: String,
    pub exe_url: String,
    pub exe_size: u64,
    pub sha256_url: String,
}

/// Asset URLs from the API must be `https://github.com/...` (reqwest then follows GitHub's own
/// redirect to the release-asset CDN; the client is https-only).
pub fn is_trusted_asset_url(url: &str) -> bool {
    reqwest::Url::parse(url).is_ok_and(|u| u.scheme() == "https" && u.host_str().is_some_and(|h| h.eq_ignore_ascii_case("github.com")))
}

/// The portable exe asset and its `<name>.sha256`; `None` when either is missing or an asset URL
/// is not a trusted GitHub https URL.
pub fn pick_portable(release: &GhRelease) -> Option<UpdateInfo> {
    let exe = release.assets.iter().find(|a| a.name.to_ascii_lowercase().ends_with("-portable.exe"))?;
    let sha = release.assets.iter().find(|a| a.name.eq_ignore_ascii_case(&format!("{}.sha256", exe.name)))?;
    if !is_trusted_asset_url(&exe.browser_download_url) || !is_trusted_asset_url(&sha.browser_download_url) {
        return None;
    }
    let (major, minor, patch) = parse_version(&release.tag_name)?;
    Some(UpdateInfo {
        version: format!("{major}.{minor}.{patch}"),
        notes_url: release.html_url.clone(),
        exe_name: exe.name.clone(),
        exe_url: exe.browser_download_url.clone(),
        exe_size: exe.size,
        sha256_url: sha.browser_download_url.clone(),
    })
}

/// Result of comparing the latest release with the running version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheck {
    UpToDate,
    Available(UpdateInfo),
    /// A newer release exists but has no (trusted) portable exe + `.sha256`: not auto-installable.
    NotInstallable { version: String, notes_url: String },
}

/// Pre-release tags are skipped (treated as up to date).
pub fn check_release(release: &GhRelease, current: &str) -> UpdateCheck {
    if is_prerelease(&release.tag_name) || !is_newer(&release.tag_name, current) {
        return UpdateCheck::UpToDate;
    }
    match pick_portable(release) {
        Some(info) => UpdateCheck::Available(info),
        None => {
            let (major, minor, patch) = parse_version(&release.tag_name).unwrap_or_default();
            UpdateCheck::NotInstallable { version: format!("{major}.{minor}.{patch}"), notes_url: release.html_url.clone() }
        }
    }
}

/// The installable update newer than `current`, if any.
pub fn update_from(release: &GhRelease, current: &str) -> Option<UpdateInfo> {
    match check_release(release, current) {
        UpdateCheck::Available(info) => Some(info),
        _ => None,
    }
}

/// The updater's HTTP client: https only (also across redirects).
pub fn http_client() -> Result<reqwest::blocking::Client> {
    http_client_with(true)
}

/// `https_only = false` exists for tests against a local plain-http server.
pub fn http_client_with(https_only: bool) -> Result<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .https_only(https_only)
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(10))
        .build()
        .context("không tạo được HTTP client")
}

/// What `releases/latest` answered.
pub enum Fetched {
    /// 304 to our `If-None-Match`: same release as when the ETag was stored (costs no API quota).
    NotModified,
    Modified { release: GhRelease, etag: Option<String> },
}

/// GitHub's latest (non-prerelease) release. `etag` = a stored validator to send as
/// `If-None-Match`. Errors (offline, rate limit) are for the caller to drop silently on
/// automatic checks.
pub fn fetch_latest(etag: Option<&str>) -> Result<Fetched> {
    let mut request = http_client()?.get(LATEST_RELEASE_URL).header("Accept", "application/vnd.github+json").timeout(Duration::from_secs(15));
    if let Some(etag) = etag {
        request = request.header(reqwest::header::IF_NONE_MATCH, etag);
    }
    let response = request.send().context("không kết nối được GitHub")?;
    let status = response.status();
    if status == reqwest::StatusCode::NOT_MODIFIED {
        return Ok(Fetched::NotModified);
    }
    anyhow::ensure!(status.is_success(), "GitHub trả về HTTP {status}");
    let etag = response.headers().get(reqwest::header::ETAG).and_then(|v| v.to_str().ok()).map(str::to_owned);
    let release = response.json().context("dữ liệu release không đúng định dạng")?;
    Ok(Fetched::Modified { release, etag })
}

/// Turns a fetch result into the check outcome plus the ETag to store for next time. The ETag is
/// kept only while the answer is `UpToDate`: a 304 must never hide a newer release the user has
/// not installed yet.
pub fn interpret_fetch(fetched: Fetched, current: &str, known_etag: Option<&str>) -> (UpdateCheck, Option<String>) {
    match fetched {
        Fetched::NotModified => (UpdateCheck::UpToDate, known_etag.map(str::to_owned)),
        Fetched::Modified { release, etag } => {
            let check = check_release(&release, current);
            let keep = matches!(check, UpdateCheck::UpToDate).then_some(etag).flatten();
            (check, keep)
        }
    }
}

/// Fetches the latest release and compares it with `current`; returns the ETag to store.
pub fn check_for_update(current: &str, known_etag: Option<&str>) -> Result<(UpdateCheck, Option<String>)> {
    Ok(interpret_fetch(fetch_latest(known_etag)?, current, known_etag))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateState {
    /// Cài đặt > "Tự kiểm tra bản cập nhật".
    pub auto_check: bool,
    pub last_check_ms: u64,
    /// Version the owner hid the banner for; not announced again.
    pub dismissed_version: Option<String>,
    /// ETag of `releases/latest` from the last "up to date" answer, and the app version it was
    /// stored for (a different running version must not trust it).
    pub etag: Option<String>,
    pub etag_app_version: Option<String>,
    /// Start of the last "Kiểm tra ngay" (rate-limit friendliness).
    pub last_manual_check_ms: u64,
}

impl Default for UpdateState {
    fn default() -> Self {
        Self { auto_check: true, last_check_ms: 0, dismissed_version: None, etag: None, etag_app_version: None, last_manual_check_ms: 0 }
    }
}

impl UpdateState {
    /// The stored ETag if it was recorded by this app version.
    pub fn etag_for(&self, current: &str) -> Option<&str> {
        (self.etag_app_version.as_deref() == Some(current)).then_some(self.etag.as_deref()).flatten()
    }

    pub fn remember_etag(&mut self, current: &str, etag: Option<String>) {
        self.etag_app_version = etag.is_some().then(|| current.to_owned());
        self.etag = etag;
    }

    /// Milliseconds left before a manual check is allowed again (0 = allowed now).
    pub fn manual_check_wait_ms(&self, now_ms: u64) -> u64 {
        if self.last_manual_check_ms == 0 {
            return 0;
        }
        MANUAL_CHECK_MIN_GAP_MS.saturating_sub(now_ms.saturating_sub(self.last_manual_check_ms))
    }

    /// An automatic check should run now (never checked yet, or the last one is 6 h old).
    pub fn auto_check_due(&self, now_ms: u64) -> bool {
        self.auto_check && (self.last_check_ms == 0 || now_ms.saturating_sub(self.last_check_ms) >= CHECK_EVERY_MS)
    }

    /// Records a finished check: success waits the full 6 h, failure only `RETRY_AFTER_ERROR_MS`.
    pub fn mark_checked(&mut self, now_ms: u64, ok: bool) {
        let stamp = if ok { now_ms } else { now_ms.saturating_sub(CHECK_EVERY_MS - RETRY_AFTER_ERROR_MS) };
        self.last_check_ms = stamp.max(1); // 0 means "never checked"
    }

    pub fn is_dismissed(&self, version: &str) -> bool {
        self.dismissed_version.as_deref() == Some(version)
    }

    pub fn load() -> UpdateState {
        std::fs::read(state_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    /// Best effort: a failed write only means an extra check next start.
    pub fn save(&self) {
        let _ = std::fs::create_dir_all(cache_dir());
        if let Ok(bytes) = serde_json::to_vec_pretty(self) {
            let _ = std::fs::write(state_file(), bytes);
        }
    }
}

fn state_file() -> std::path::PathBuf {
    cache_dir().join("update-state.json")
}
