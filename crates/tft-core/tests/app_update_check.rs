//! Self-update check: semver comparison (with / without `v`), portable asset choice, auto-check
//! timing and dismissed versions.

use tft_core::app_update_check::{CHECK_EVERY_MS, GhAsset, GhRelease, UpdateState, is_newer, parse_version, pick_portable, update_from};

fn asset(name: &str) -> GhAsset {
    GhAsset { name: name.into(), browser_download_url: format!("https://example.test/{name}"), size: 42 }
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
    let release = tft_core::app_update_check::fetch_latest().unwrap();
    let info = pick_portable(&release).expect("latest release has *-portable.exe + .sha256");
    println!("latest {} → {} ({} bytes)", release.tag_name, info.exe_name, info.exe_size);
    assert!(update_from(&release, "0.0.1").is_some());
}
