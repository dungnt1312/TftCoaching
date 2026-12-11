//! Self-update, part 2: install a release found by `app_update_check`.
//! 1. `download_update`: the portable exe goes to `<exe>.new` next to the running exe (same
//!    volume, so the swap is a rename), then its SHA-256 must match the release's `.sha256`.
//! 2. `swap_in`: running exe → `<exe>.old` (Windows allows renaming a running exe), `.new` → exe
//!    path. A failure in between puts the old exe back.
//! 3. The app starts the new exe and quits; if starting fails, `roll_back` restores the old one.
//! 4. Next start: `cleanup_after_update` deletes `.old` (and a leftover `.new`).

use crate::app_update_check::{UpdateInfo, http_client};
use anyhow::{Context, Result};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

fn sibling(exe: &Path, suffix: &str) -> PathBuf {
    let name = exe.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "TftCoaching.exe".into());
    exe.with_file_name(format!("{name}{suffix}"))
}

/// Where the previous exe is kept until the next start.
pub fn old_path(exe: &Path) -> PathBuf {
    sibling(exe, ".old")
}

/// Where the downloaded exe waits before the swap.
pub fn new_path(exe: &Path) -> PathBuf {
    sibling(exe, ".new")
}

/// The hash in a `.sha256` file (`<64 hex>  <name>`, any case), lowercased.
pub fn parse_sha256(text: &str) -> Option<String> {
    let hash = text.split_whitespace().next()?;
    (hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit())).then(|| hash.to_ascii_lowercase())
}

pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file = std::fs::File::open(path).with_context(|| format!("không mở được {}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// `path`'s SHA-256 equals `expected` (hex, any case).
pub fn verify_sha256(path: &Path, expected: &str) -> Result<()> {
    let actual = sha256_file(path)?;
    anyhow::ensure!(actual.eq_ignore_ascii_case(expected.trim()), "mã SHA-256 không khớp (tải lỗi hoặc file bị thay đổi)");
    Ok(())
}

/// Downloads the update next to `exe` (as `<exe>.new`) and checks its SHA-256.
/// `on_progress(done, total)` is called while downloading (`total` 0 = unknown).
pub fn download_update(info: &UpdateInfo, exe: &Path, on_progress: &mut dyn FnMut(u64, u64)) -> Result<PathBuf> {
    let client = http_client()?;
    let sha_text = client
        .get(&info.sha256_url)
        .timeout(Duration::from_secs(30))
        .send()
        .and_then(|r| r.error_for_status())
        .and_then(|r| r.text())
        .context("không tải được file .sha256")?;
    let expected = parse_sha256(&sha_text).context("file .sha256 không hợp lệ")?;

    let target = new_path(exe);
    let mut response = client
        .get(&info.exe_url)
        .timeout(Duration::from_secs(15 * 60))
        .send()
        .and_then(|r| r.error_for_status())
        .context("không tải được bản cập nhật")?;
    let total = response.content_length().unwrap_or(info.exe_size);
    let result = (|| -> Result<()> {
        let mut file = std::fs::File::create(&target).with_context(|| format!("không ghi được {}", target.display()))?;
        let mut buf = vec![0u8; 64 * 1024];
        let mut done = 0u64;
        loop {
            let n = response.read(&mut buf).context("mất kết nối khi tải")?;
            if n == 0 {
                break;
            }
            file.write_all(&buf[..n]).context("không ghi được bản cập nhật")?;
            done += n as u64;
            on_progress(done, total);
        }
        file.flush()?;
        drop(file);
        verify_sha256(&target, &expected)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&target);
    }
    result.map(|()| target)
}

/// Puts `new` at `exe`'s path, keeping the running exe as `<exe>.old`. On failure the old exe is
/// back at `exe` and the error is returned.
pub fn swap_in(exe: &Path, new: &Path) -> Result<()> {
    let old = old_path(exe);
    if old.exists() {
        std::fs::remove_file(&old).with_context(|| format!("không xoá được {}", old.display()))?;
    }
    std::fs::rename(exe, &old).context("không đổi tên được exe đang chạy")?;
    if let Err(err) = std::fs::rename(new, exe) {
        let _ = std::fs::rename(&old, exe);
        return Err(err).context("không đặt được exe mới");
    }
    Ok(())
}

/// After `swap_in`, when the new exe cannot be started: the old exe goes back to `exe`.
pub fn roll_back(exe: &Path) -> Result<()> {
    let old = old_path(exe);
    anyhow::ensure!(old.exists(), "không còn bản cũ để khôi phục");
    if exe.exists() {
        std::fs::remove_file(exe).context("không xoá được exe mới")?;
    }
    std::fs::rename(&old, exe).context("không khôi phục được exe cũ")
}

/// Next start after an update: removes `<exe>.old` and a leftover `<exe>.new`. Best effort.
pub fn cleanup_after_update(exe: &Path) {
    let _ = std::fs::remove_file(old_path(exe));
    let _ = std::fs::remove_file(new_path(exe));
}
