//! Self-update check: semver comparison (with / without `v`), portable asset choice, auto-check
//! timing and dismissed versions.

use tft_core::app_update_check::{
    CHECK_EVERY_MS, GhAsset, GhRelease, RETRY_AFTER_ERROR_MS, UpdateCheck, UpdateState, check_release, is_newer, is_prerelease, is_trusted_asset_url, parse_version, pick_portable,
    update_from,
};

fn asset(name: &str) -> GhAsset {
    GhAsset { name: name.into(), browser_download_url: format!("https://github.com/dungnt1312/TftCoaching/releases/download/x/{name}"), size: 42 }
}

fn release(tag: &str, assets: &[&str]) -> GhRelease {
    GhRelease { tag_name: tag.into(), html_url: format!("https://example.test/releases/{tag}"), assets: assets.iter().map(|a| asset(a)).collect() }
}

#[test]
fn semver_compare_with_and_without_v() {
    assert_eq!(parse_version("v1.2.3"), Some((1, 2, 3)));
    assert_eq!(parse_version("1.2.3"), Some((1, 2, 3)));
    assert_eq!(parse_version("V0.10.0-beta.1"), Some((0, 10, 0)));
    assert_eq!(parse_version("1.2"), None);
    assert_eq!(parse_version("1.2.3.4"), None);
    assert_eq!(parse_version("latest"), None);

    assert!(is_newer("v0.2.0", "0.1.0"));
    assert!(is_newer("0.10.0", "v0.9.9")); // numeric, not text order
    assert!(is_newer("v1.0.0", "0.99.99"));
    assert!(!is_newer("v0.2.0", "0.2.0"));
    assert!(!is_newer("v0.1.9", "0.2.0"));
    assert!(!is_newer("nightly", "0.1.0"));
}

#[test]
fn picks_portable_exe_and_its_sha() {
    let r = release(
        "v0.3.0",
        &[
            "TftCoaching-v0.3.0-windows-x64.zip",
            "TftCoaching-v0.3.0-windows-x64.zip.sha256",
            "TftCoaching-v0.3.0-portable.exe.sha256",
            "TftCoaching-v0.3.0-portable.exe",
        ],
    );
    let info = pick_portable(&r).unwrap();
    assert_eq!(info.version, "0.3.0");
    assert_eq!(info.exe_name, "TftCoaching-v0.3.0-portable.exe");
    assert!(info.exe_url.ends_with("/TftCoaching-v0.3.0-portable.exe"));
    assert!(info.sha256_url.ends_with("/TftCoaching-v0.3.0-portable.exe.sha256"));
    assert_eq!(info.notes_url, "https://example.test/releases/v0.3.0");

    // No portable exe, or no matching .sha256 → nothing to install.
    assert!(pick_portable(&release("v0.3.0", &["TftCoaching-v0.3.0-windows-x64.zip", "TftCoaching-v0.3.0-windows-x64.zip.sha256"])).is_none());
    assert!(pick_portable(&release("v0.3.0", &["TftCoaching-v0.3.0-portable.exe", "other.exe.sha256"])).is_none());

    // Only newer releases are offered.
    let full = &["TftCoaching-v0.3.0-portable.exe", "TftCoaching-v0.3.0-portable.exe.sha256"];
    assert!(update_from(&release("v0.3.0", full), "0.2.0").is_some());
    assert!(update_from(&release("v0.3.0", full), "0.3.0").is_none());
}

const FULL: &[&str] = &["TftCoaching-v0.3.0-portable.exe", "TftCoaching-v0.3.0-portable.exe.sha256"];

#[test]
fn pre_release_versions_are_never_offered() {
    assert!(is_prerelease("v0.3.0-rc.1"));
    assert!(is_prerelease("0.3.0-beta"));
    assert!(!is_prerelease("v0.3.0"));
    assert!(!is_prerelease("v0.3.0+build-5")); // build metadata only
    assert_eq!(check_release(&release("v0.3.0-rc.1", FULL), "0.2.0"), UpdateCheck::UpToDate);
    assert!(update_from(&release("v0.3.0-rc.1", FULL), "0.2.0").is_none());
    assert!(matches!(check_release(&release("v0.3.0", FULL), "0.2.0"), UpdateCheck::Available(_)));
}

#[test]
fn newer_release_without_installable_assets_is_reported() {
    // Newer, but the .sha256 is missing → "newer, cannot auto-install" with the release link.
    let r = release("v0.3.0", &["TftCoaching-v0.3.0-portable.exe"]);
    assert_eq!(check_release(&r, "0.2.0"), UpdateCheck::NotInstallable { version: "0.3.0".into(), notes_url: "https://example.test/releases/v0.3.0".into() });
    // Not newer → plain up to date, whatever the assets.
    assert_eq!(check_release(&r, "0.3.0"), UpdateCheck::UpToDate);
}

#[test]
fn asset_urls_must_be_https_github() {
    assert!(is_trusted_asset_url("https://github.com/dungnt1312/TftCoaching/releases/download/v1/a.exe"));
    assert!(!is_trusted_asset_url("http://github.com/x/a.exe"));
    assert!(!is_trusted_asset_url("https://evil.example/github.com/a.exe"));
    assert!(!is_trusted_asset_url("https://github.com.evil.example/a.exe"));
    assert!(!is_trusted_asset_url("not a url"));
    let mut r = release("v0.3.0", FULL);
    r.assets[0].browser_download_url = "http://github.com/a.exe".into();
    assert!(pick_portable(&r).is_none());
    assert!(matches!(check_release(&r, "0.2.0"), UpdateCheck::NotInstallable { .. }));
}

#[test]
fn failed_check_is_retried_after_fifteen_minutes() {
    let now = 10 * CHECK_EVERY_MS;
    let mut ok = UpdateState::default();
    ok.mark_checked(now, true);
    assert_eq!(ok.last_check_ms, now);
    assert!(!ok.auto_check_due(now + CHECK_EVERY_MS - 1));

    let mut failed = UpdateState::default();
    failed.mark_checked(now, false);
    assert!(!failed.auto_check_due(now + RETRY_AFTER_ERROR_MS - 1));
    assert!(failed.auto_check_due(now + RETRY_AFTER_ERROR_MS));
    // Early in the epoch the stamp never becomes 0 ("never checked").
    let mut early = UpdateState::default();
    early.mark_checked(5, false);
    assert!(early.last_check_ms >= 1);
}

#[test]
fn auto_check_every_six_hours_unless_off() {
    let state = UpdateState { last_check_ms: 1_000, ..UpdateState::default() };
    assert!(state.auto_check);
    assert!(!state.auto_check_due(1_000 + CHECK_EVERY_MS - 1));
    assert!(state.auto_check_due(1_000 + CHECK_EVERY_MS));
    assert!(UpdateState::default().auto_check_due(5));
    let off = UpdateState { auto_check: false, ..UpdateState::default() };
    assert!(!off.auto_check_due(u64::MAX));

    let dismissed = UpdateState { dismissed_version: Some("0.3.0".into()), ..UpdateState::default() };
    assert!(dismissed.is_dismissed("0.3.0"));
    assert!(!dismissed.is_dismissed("0.3.1"));
    // A state file from before the switch existed still defaults to "on".
    let old: UpdateState = serde_json::from_str(r#"{"last_check_ms":7}"#).unwrap();
    assert!(old.auto_check);
}

/// Live GitHub API (network): `cargo test -p tft-core --test app_update_check -- --ignored`.
#[test]
#[ignore]
fn live_latest_release_has_portable_asset() {
    use tft_core::app_update_check::{Fetched, fetch_latest};
    let Fetched::Modified { release, etag } = fetch_latest(None).unwrap() else { panic!("no ETag sent, 304 impossible") };
    let info = pick_portable(&release).expect("latest release has *-portable.exe + .sha256");
    println!("latest {} → {} ({} bytes)", release.tag_name, info.exe_name, info.exe_size);
    assert!(update_from(&release, "0.0.1").is_some());
    // Sending the ETag back must give a 304 (no quota cost).
    if let Some(etag) = etag {
        assert!(matches!(fetch_latest(Some(&etag)).unwrap(), Fetched::NotModified));
    }
}

#[test]
fn etag_is_kept_only_for_an_up_to_date_answer() {
    use tft_core::app_update_check::{Fetched, interpret_fetch};
    let modified = |tag: &str, etag: &str| Fetched::Modified { release: release(tag, &["a-portable.exe", "a-portable.exe.sha256"]), etag: Some(etag.into()) };

    // Same version as running: up to date, ETag stored.
    let (check, etag) = interpret_fetch(modified("v0.2.0", "\"abc\""), "0.2.0", None);
    assert_eq!(check, UpdateCheck::UpToDate);
    assert_eq!(etag.as_deref(), Some("\"abc\""));
    // A newer release: offered, and its ETag is NOT stored (a later 304 must not hide it).
    let (check, etag) = interpret_fetch(modified("v0.3.0", "\"def\""), "0.2.0", Some("\"old\""));
    assert!(matches!(check, UpdateCheck::Available(_)));
    assert_eq!(etag, None);
    // 304: up to date, the known ETag stays.
    let (check, etag) = interpret_fetch(Fetched::NotModified, "0.2.0", Some("\"abc\""));
    assert_eq!(check, UpdateCheck::UpToDate);
    assert_eq!(etag.as_deref(), Some("\"abc\""));
}

#[test]
fn etag_only_trusted_for_the_app_version_that_stored_it() {
    let mut state = UpdateState::default();
    assert_eq!(state.etag_for("0.2.0"), None);
    state.remember_etag("0.2.0", Some("\"abc\"".into()));
    assert_eq!(state.etag_for("0.2.0"), Some("\"abc\""));
    assert_eq!(state.etag_for("0.1.0"), None);
    state.remember_etag("0.2.0", None);
    assert_eq!(state.etag_for("0.2.0"), None);
    // Old state files without the new fields still load.
    let old: UpdateState = serde_json::from_str(r#"{"last_check_ms":7}"#).unwrap();
    assert_eq!((old.etag, old.last_manual_check_ms), (None, 0));
}

#[test]
fn manual_check_needs_a_minute_between_checks() {
    use tft_core::app_update_check::MANUAL_CHECK_MIN_GAP_MS;
    let mut state = UpdateState::default();
    assert_eq!(state.manual_check_wait_ms(5), 0);
    state.last_manual_check_ms = 100_000;
    assert_eq!(state.manual_check_wait_ms(100_000), MANUAL_CHECK_MIN_GAP_MS);
    assert_eq!(state.manual_check_wait_ms(100_000 + 45_000), 15_000);
    assert_eq!(state.manual_check_wait_ms(100_000 + MANUAL_CHECK_MIN_GAP_MS), 0);
    assert_eq!(state.manual_check_wait_ms(50_000), MANUAL_CHECK_MIN_GAP_MS); // clock went backwards
}
