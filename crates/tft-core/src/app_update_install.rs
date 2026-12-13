//! Self-update, part 2: install a release found by `app_update_check`.
//! 1. `download_update`: the portable exe goes to `<exe>.new` next to the running exe (same
//!    volume, so the swap is a rename), then its SHA-256 must match the release's `.sha256`.
//!    No total timeout: a stalled connection (no bytes for `stall_timeout`) or a dropped one is
//!    retried, resuming with `Range: bytes=<done>-`; the download can be cancelled. A `.new` that
//!    already matches the hash is reused. Then `<exe>.new --self-check` must exit 0.
//! 2. `swap_in`: running exe → `<exe>.old` (Windows allows renaming a running exe), `.new` → exe
//!    path. A failure in between puts the old exe back.
//! 3. The app starts the new exe and quits; if starting fails, `roll_back` restores the old one.
//! 4. Next start: `cleanup_after_update` deletes `.old` (and leftover `.new` / `.bad`).

use crate::app_update_check::{UpdateInfo, http_client};
use anyhow::{Context, Result};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, sync_channel};
use std::time::{Duration, Instant};

/// The download was cancelled by the user (`<exe>.new` is already removed).
#[derive(Debug)]
pub struct Cancelled;

impl std::fmt::Display for Cancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("đã huỷ tải bản cập nhật")
    }
}

impl std::error::Error for Cancelled {}

/// Knobs of the resumable download (the defaults are what the app uses).
#[derive(Debug, Clone)]
pub struct DownloadOptions {
    /// No bytes for this long = the attempt is dropped and resumed.
    pub stall_timeout: Duration,
    /// Consecutive attempts without any new byte before giving up.
    pub max_retries: u32,
    /// Upper bound of one HTTP request; only there so an abandoned reader thread ends eventually
    /// (a resumed attempt continues where the previous one stopped).
    pub request_timeout: Duration,
    /// Pause before retry n (n × this, at most 5 ×).
    pub retry_pause: Duration,
}

impl Default for DownloadOptions {
    fn default() -> Self {
        Self { stall_timeout: Duration::from_secs(30), max_retries: 4, request_timeout: Duration::from_secs(20 * 60), retry_pause: Duration::from_secs(2) }
    }
}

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

/// Where a new exe that failed to start is parked during `roll_back`.
pub fn bad_path(exe: &Path) -> PathBuf {
    sibling(exe, ".bad")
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
/// `on_progress(done, total)` is called while downloading (`total` 0 = unknown). Setting
/// `cancel` aborts with [`Cancelled`] and removes the partial file.
/// The hash-checked file must also start (`--self-check`) before it is returned; otherwise it is
/// deleted and the error says why.
pub fn download_update(info: &UpdateInfo, exe: &Path, cancel: &AtomicBool, on_progress: &mut dyn FnMut(u64, u64)) -> Result<PathBuf> {
    let new = download_update_with(&http_client()?, &DownloadOptions::default(), info, exe, cancel, on_progress)?;
    if let Err(err) = self_check(&new) {
        let _ = std::fs::remove_file(&new);
        return Err(err);
    }
    Ok(new)
}

/// How long the downloaded exe gets to answer `--self-check`.
pub const SELF_CHECK_TIMEOUT: Duration = Duration::from_secs(20);

/// Runs `new --self-check` hidden; it must exit with code 0 within [`SELF_CHECK_TIMEOUT`].
/// Catches a build that is intact (hash ok) but cannot start (missing DLL, blocked by AV, ...).
pub fn self_check(new: &Path) -> Result<()> {
    run_self_check_with(new, &["--self-check"], SELF_CHECK_TIMEOUT)
}

/// `Command::new(path)` passes the full path as the application name, so a `<exe>.new` file
/// without an `.exe` extension starts fine on Windows.
pub fn run_self_check_with(program: &Path, args: &[&str], timeout: Duration) -> Result<()> {
    let mut command = std::process::Command::new(program);
    command.args(args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = command.spawn().context("bản mới không chạy được (không khởi động được tiến trình)")?;
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait().context("không theo dõi được bản mới khi tự kiểm tra")? {
            Some(status) if status.success() => return Ok(()),
            Some(status) => anyhow::bail!("bản mới tự kiểm tra thất bại ({status})"),
            None if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                anyhow::bail!("bản mới không phản hồi khi tự kiểm tra (quá {} giây)", timeout.as_secs());
            }
            None => std::thread::sleep(Duration::from_millis(50)),
        }
    }
}

/// How one download attempt ended.
enum Attempt {
    Complete,
    /// Connection dropped / stalled / 5xx: resume. `progressed` = new bytes arrived this time.
    Retry { error: anyhow::Error, progressed: bool },
    /// 404 and similar: more tries will not help.
    Fatal(anyhow::Error),
}

pub fn download_update_with(
    client: &reqwest::blocking::Client,
    opts: &DownloadOptions,
    info: &UpdateInfo,
    exe: &Path,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(u64, u64),
) -> Result<PathBuf> {
    let sha_text = client
        .get(&info.sha256_url)
        .timeout(Duration::from_secs(30))
        .send()
        .and_then(|r| r.error_for_status())
        .and_then(|r| r.text())
        .context("không tải được file .sha256")?;
    let expected = parse_sha256(&sha_text).context("file .sha256 không hợp lệ")?;

    let target = new_path(exe);
    // A `.new` left by an earlier attempt that already matches the release: nothing to download.
    if target.is_file() && verify_sha256(&target, &expected).is_ok() {
        let size = std::fs::metadata(&target).map(|m| m.len()).unwrap_or(0);
        on_progress(size, size);
        return Ok(target);
    }
    let result = download_with_resume(client, opts, info, &target, cancel, on_progress).and_then(|()| {
        // Flush to disk before the swap: a power cut right after restart must not leave a zero-filled exe.
        std::fs::OpenOptions::new().write(true).open(&target).and_then(|f| f.sync_all()).with_context(|| format!("không ghi được {}", target.display()))?;
        verify_sha256(&target, &expected)
    });
    if result.is_err() {
        let _ = std::fs::remove_file(&target);
    }
    result.map(|()| target)
}

/// Attempts until the whole body is in `target`; the partial file is kept between attempts.
fn download_with_resume(
    client: &reqwest::blocking::Client,
    opts: &DownloadOptions,
    info: &UpdateInfo,
    target: &Path,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(u64, u64),
) -> Result<()> {
    let mut done = 0u64;
    let mut total = info.exe_size;
    let mut failures = 0u32;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(Cancelled.into());
        }
        match attempt(client, opts, info, target, &mut done, &mut total, cancel, on_progress)? {
            Attempt::Complete => return Ok(()),
            Attempt::Fatal(error) => return Err(error),
            Attempt::Retry { error, progressed } => {
                failures = if progressed { 1 } else { failures + 1 };
                if failures > opts.max_retries {
                    return Err(error.context("tải bản cập nhật thất bại sau nhiều lần thử"));
                }
                // Short pause (cancel-aware) before resuming.
                let pause_until = Instant::now() + opts.retry_pause * failures.min(5);
                while Instant::now() < pause_until {
                    if cancel.load(Ordering::Relaxed) {
                        return Err(Cancelled.into());
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
        }
    }
}

/// One request (with `Range` when resuming). `Err` only for cancel / local file errors.
#[allow(clippy::too_many_arguments)]
fn attempt(
    client: &reqwest::blocking::Client,
    opts: &DownloadOptions,
    info: &UpdateInfo,
    target: &Path,
    done: &mut u64,
    total: &mut u64,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(u64, u64),
) -> Result<Attempt> {
    let mut request = client.get(&info.exe_url).timeout(opts.request_timeout);
    if *done > 0 {
        request = request.header(reqwest::header::RANGE, format!("bytes={done}-"));
    }
    let response = match request.send() {
        Ok(r) => r,
        Err(e) => return Ok(Attempt::Retry { error: anyhow::Error::new(e).context("không kết nối được máy chủ tải"), progressed: false }),
    };
    let status = response.status();
    if status == reqwest::StatusCode::RANGE_NOT_SATISFIABLE {
        // The partial file is not usable as a prefix: start over.
        *done = 0;
        return Ok(Attempt::Retry { error: anyhow::anyhow!("máy chủ từ chối tải tiếp (HTTP 416)"), progressed: false });
    }
    if status.is_server_error() {
        return Ok(Attempt::Retry { error: anyhow::anyhow!("máy chủ trả về HTTP {status}"), progressed: false });
    }
    if !status.is_success() {
        return Ok(Attempt::Fatal(anyhow::anyhow!("không tải được bản cập nhật (HTTP {status})")));
    }
    // 206 = the server honours the range; a plain 200 sends the whole body again: restart.
    let resumed = *done > 0 && status == reqwest::StatusCode::PARTIAL_CONTENT;
    let mut file = if resumed {
        std::fs::OpenOptions::new().append(true).open(target)
    } else {
        *done = 0;
        *total = response.content_length().unwrap_or(info.exe_size);
        std::fs::File::create(target)
    }
    .with_context(|| format!("không ghi được {}", target.display()))?;

    // Reads run on their own thread so a dead connection can be detected (and the app cancelled)
    // without a total timeout; an abandoned reader ends at `request_timeout` at the latest.
    let (tx, rx) = sync_channel::<std::io::Result<Vec<u8>>>(8);
    std::thread::spawn(move || {
        let mut response = response;
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let msg = match response.read(&mut buf) {
                Ok(0) => Ok(Vec::new()),
                Ok(n) => Ok(buf[..n].to_vec()),
                Err(e) => Err(e),
            };
            let last = !matches!(&msg, Ok(chunk) if !chunk.is_empty());
            if tx.send(msg).is_err() || last {
                break;
            }
        }
    });

    let mut progressed = false;
    let mut last_data = Instant::now();
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(Cancelled.into());
        }
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(Ok(chunk)) if chunk.is_empty() => {
                file.flush()?;
                // A clean end before the announced size (e.g. a chunked body cut by a proxy) is
                // a drop too: resume instead of failing the hash check.
                if *total > 0 && *done < *total {
                    return Ok(Attempt::Retry { error: anyhow::anyhow!("máy chủ ngắt sớm ({done} / {total} byte)"), progressed });
                }
                return Ok(Attempt::Complete);
            }
            Ok(Ok(chunk)) => {
                file.write_all(&chunk).context("không ghi được bản cập nhật")?;
                *done += chunk.len() as u64;
                progressed = true;
                last_data = Instant::now();
                on_progress(*done, *total);
            }
            Ok(Err(e)) => return Ok(Attempt::Retry { error: anyhow::Error::new(e).context("mất kết nối khi tải"), progressed }),
            Err(RecvTimeoutError::Timeout) => {
                if last_data.elapsed() >= opts.stall_timeout {
                    return Ok(Attempt::Retry { error: anyhow::anyhow!("không nhận được dữ liệu trong {} giây", opts.stall_timeout.as_secs()), progressed });
                }
            }
            Err(RecvTimeoutError::Disconnected) => return Ok(Attempt::Retry { error: anyhow::anyhow!("mất kết nối khi tải"), progressed }),
        }
    }
}

/// Removes a partial / finished `<exe>.new` (cancel, window close). Best effort.
pub fn discard_download(exe: &Path) {
    let _ = std::fs::remove_file(new_path(exe));
}

/// Puts `new` at `exe`'s path, keeping the running exe as `<exe>.old`. On failure the old exe is
/// back at `exe`; if even that fails, the error says where the old exe is.
pub fn swap_in(exe: &Path, new: &Path) -> Result<()> {
    swap_in_with(exe, new, &|from, to| std::fs::rename(from, to))
}

/// `swap_in` with an injectable rename (tests make the restore step fail).
pub fn swap_in_with(exe: &Path, new: &Path, rename: &dyn Fn(&Path, &Path) -> std::io::Result<()>) -> Result<()> {
    let old = old_path(exe);
    if old.exists() {
        std::fs::remove_file(&old).with_context(|| format!("không xoá được {}", old.display()))?;
    }
    rename(exe, &old).context("không đổi tên được exe đang chạy")?;
    if let Err(err) = rename(new, exe) {
        return match rename(&old, exe) {
            Ok(()) => Err(err).context("không đặt được exe mới"),
            Err(restore) => Err(anyhow::anyhow!(
                "không đặt được exe mới ({err}) và không khôi phục được exe cũ ({restore}); bản cũ nằm ở {}",
                old.display()
            )),
        };
    }
    Ok(())
}

/// After `swap_in`, when the new exe cannot be started: the old exe goes back to `exe`.
/// Renames only (the new exe may be locked by an AV scan, which blocks deleting but not always
/// renaming): exe → `.bad`, `.old` → exe, then `.bad` is deleted best effort.
pub fn roll_back(exe: &Path) -> Result<()> {
    let old = old_path(exe);
    let bad = bad_path(exe);
    anyhow::ensure!(old.exists(), "không còn bản cũ để khôi phục");
    let _ = std::fs::remove_file(&bad);
    let parked = exe.exists();
    if parked {
        std::fs::rename(exe, &bad).context("không đặt được exe mới sang một bên")?;
    }
    if let Err(err) = std::fs::rename(&old, exe) {
        if parked {
            let _ = std::fs::rename(&bad, exe);
        }
        return Err(err).context("không khôi phục được exe cũ");
    }
    let _ = std::fs::remove_file(&bad);
    Ok(())
}

/// Next start after an update: removes `<exe>.old` and leftover `<exe>.new` / `<exe>.bad`.
/// Best effort; call it once the main window is open.
pub fn cleanup_after_update(exe: &Path) {
    for path in [old_path(exe), new_path(exe), bad_path(exe)] {
        let _ = std::fs::remove_file(path);
    }
}
