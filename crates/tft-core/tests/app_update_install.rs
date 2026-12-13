//! Self-update install: SHA-256 checks, the resumable / cancellable download against a local
//! server, and the exe swap / roll-back / cleanup, in temp folders.

use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tft_core::app_update_check::{UpdateInfo, http_client_with};
use tft_core::app_update_install::{
    Cancelled, DownloadOptions, bad_path, cleanup_after_update, download_update_with, new_path, old_path, parse_sha256, roll_back, sha256_file, swap_in, swap_in_with, verify_sha256,
};

fn temp_dir(tag: &str) -> std::path::PathBuf {
    // Unique per call: tests run in parallel and several use the same tag.
    static COUNTER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!("tft-update-{tag}-{}-{}", std::process::id(), COUNTER.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn sha256_parse_and_verify() {
    // sha256("abc")
    let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    assert_eq!(parse_sha256(&format!("{}  TftCoaching-v0.3.0-portable.exe\r\n", abc.to_uppercase())).as_deref(), Some(abc));
    assert_eq!(parse_sha256("nothex  file.exe"), None);
    assert_eq!(parse_sha256(""), None);

    let dir = temp_dir("sha");
    let file = dir.join("a.bin");
    std::fs::write(&file, b"abc").unwrap();
    assert_eq!(sha256_file(&file).unwrap(), abc);
    verify_sha256(&file, &abc.to_uppercase()).unwrap();
    assert!(verify_sha256(&file, &"0".repeat(64)).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

/// How the local server answers one `/app.exe` request (they are consumed in order; once the
/// queue is empty every request is `Normal`).
#[derive(Clone, Copy)]
enum Behavior {
    /// Honours `Range` (206) like GitHub's CDN.
    Normal,
    /// Sends `n` body bytes of the requested range, then the connection breaks.
    DropAfter(usize),
    /// Sends `n` body bytes, then goes silent for `secs` seconds.
    StallAfter(usize, u64),
    /// Ignores `Range` and answers 200 with the whole file.
    IgnoreRange,
}

/// Body of a response: `data` then either EOF, an I/O error (broken connection) or a long sleep.
struct ScriptedBody {
    data: std::io::Cursor<Vec<u8>>,
    then: Ending,
}

#[derive(Clone, Copy)]
enum Ending {
    Eof,
    Break,
    Stall(u64),
}

impl Read for ScriptedBody {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.data.read(buf)?;
        if n > 0 {
            return Ok(n);
        }
        match self.then {
            Ending::Eof => Ok(0),
            Ending::Break => Err(std::io::Error::new(std::io::ErrorKind::ConnectionReset, "scripted drop")),
            Ending::Stall(secs) => {
                std::thread::sleep(Duration::from_secs(secs));
                Err(std::io::Error::new(std::io::ErrorKind::ConnectionReset, "scripted stall ended"))
            }
        }
    }
}

struct TestServer {
    base: String,
    /// Number of `/app.exe` requests and the `Range` header of each.
    exe_requests: Arc<Mutex<Vec<Option<String>>>>,
}

/// Local release server: `/app.exe` (scripted by `script`), `/good.sha256`, `/bad.sha256`.
fn start_release_server(exe: &'static [u8], script: Vec<Behavior>) -> TestServer {
    let server = Arc::new(tiny_http::Server::http("127.0.0.1:0").unwrap());
    let base = format!("http://{}", server.server_addr().to_ip().unwrap());
    let good = sha256_hex(exe);
    let script = Arc::new(Mutex::new(std::collections::VecDeque::from(script)));
    let exe_requests = Arc::new(Mutex::new(Vec::new()));
    let log = exe_requests.clone();
    std::thread::spawn(move || {
        for request in server.incoming_requests() {
            let script = script.clone();
            let good = good.clone();
            let log = log.clone();
            // One thread per request: a stalled response must not block the next one.
            std::thread::spawn(move || match request.url() {
                "/app.exe" => {
                    let range = request.headers().iter().find(|h| h.field.equiv("Range")).map(|h| h.value.as_str().to_string());
                    log.lock().unwrap().push(range.clone());
                    let behavior = script.lock().unwrap().pop_front().unwrap_or(Behavior::Normal);
                    respond_exe(request, exe, range, behavior);
                }
                "/good.sha256" => {
                    let _ = request.respond(tiny_http::Response::from_data(format!("{}  app.exe\r\n", good.to_uppercase()).into_bytes()));
                }
                "/bad.sha256" => {
                    let _ = request.respond(tiny_http::Response::from_data(format!("{}  app.exe\r\n", "0".repeat(64)).into_bytes()));
                }
                _ => {
                    let _ = request.respond(tiny_http::Response::empty(404));
                }
            });
        }
    });
    TestServer { base, exe_requests }
}

fn respond_exe(request: tiny_http::Request, exe: &'static [u8], range: Option<String>, behavior: Behavior) {
    let start = match (&range, behavior) {
        (Some(r), Behavior::Normal | Behavior::DropAfter(_) | Behavior::StallAfter(..)) => r.strip_prefix("bytes=").and_then(|v| v.strip_suffix('-')).and_then(|v| v.parse::<usize>().ok()).unwrap_or(0),
        _ => 0,
    };
    let slice = &exe[start..];
    let (send, then) = match behavior {
        Behavior::DropAfter(n) => (&slice[..n.min(slice.len())], Ending::Break),
        Behavior::StallAfter(n, secs) => (&slice[..n.min(slice.len())], Ending::Stall(secs)),
        _ => (slice, Ending::Eof),
    };
    let body = ScriptedBody { data: std::io::Cursor::new(send.to_vec()), then };
    let mut headers = Vec::new();
    let status = if start > 0 {
        headers.push(tiny_http::Header::from_bytes(&b"Content-Range"[..], format!("bytes {start}-{}/{}", exe.len() - 1, exe.len())).unwrap());
        206
    } else {
        200
    };
    let _ = request.respond(tiny_http::Response::new(tiny_http::StatusCode(status), headers, body, Some(slice.len()), None));
}

fn sha256_hex(bytes: &[u8]) -> String {
    let dir = temp_dir("hash");
    let file = dir.join("f");
    std::fs::write(&file, bytes).unwrap();
    let hex = sha256_file(&file).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    hex
}

/// `exe_size` = what the API reports; used for progress when the response has no Content-Length.
fn info(base: &str, sha: &str, size: u64) -> UpdateInfo {
    UpdateInfo {
        version: "9.9.9".into(),
        notes_url: String::new(),
        exe_name: "app.exe".into(),
        exe_url: format!("{base}/app.exe"),
        exe_size: size,
        sha256_url: format!("{base}/{sha}"),
    }
}

/// Fast knobs for tests: 1.5 s stall limit, no pause between retries.
fn quick() -> DownloadOptions {
    DownloadOptions { stall_timeout: Duration::from_millis(1500), max_retries: 3, request_timeout: Duration::from_secs(30), retry_pause: Duration::from_millis(10) }
}

fn plain_http() -> reqwest::blocking::Client {
    http_client_with(false).unwrap()
}

/// 300 000 bytes that differ from position to position (a resume at the wrong offset changes the hash).
fn sample_exe() -> &'static [u8] {
    static BYTES: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    BYTES.get_or_init(|| (0..300_000u32).map(|i| (i % 251) as u8).collect())
}

fn download(server: &TestServer, sha: &str, exe: &std::path::Path, cancel: &AtomicBool, last: &mut (u64, u64)) -> anyhow::Result<std::path::PathBuf> {
    download_update_with(&plain_http(), &quick(), &info(&server.base, sha, sample_exe().len() as u64), exe, cancel, &mut |done, total| *last = (done, total))
}

#[test]
fn download_verify_then_swap() {
    let server = start_release_server(sample_exe(), vec![]);
    let dir = temp_dir("download");
    let exe = dir.join("TftCoaching.exe");
    std::fs::write(&exe, b"running build").unwrap();
    let cancel = AtomicBool::new(false);
    let mut last = (0, 0);

    // Hash mismatch → error, nothing left behind, running exe untouched.
    let err = download(&server, "bad.sha256", &exe, &cancel, &mut last).unwrap_err();
    assert!(format!("{err:#}").contains("SHA-256"), "{err:#}");
    assert!(!new_path(&exe).exists());
    assert_eq!(std::fs::read(&exe).unwrap(), b"running build");

    // Good hash → `<exe>.new` with progress reported up to the full size, then the swap.
    let new = download(&server, "good.sha256", &exe, &cancel, &mut last).unwrap();
    assert_eq!(new, new_path(&exe));
    assert_eq!(last, (sample_exe().len() as u64, sample_exe().len() as u64));
    swap_in(&exe, &new).unwrap();
    assert_eq!(std::fs::read(&exe).unwrap(), sample_exe());
    assert_eq!(std::fs::read(old_path(&exe)).unwrap(), b"running build");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn https_only_client_refuses_plain_http() {
    let server = start_release_server(sample_exe(), vec![]);
    let dir = temp_dir("httpsonly");
    let exe = dir.join("TftCoaching.exe");
    let strict = http_client_with(true).unwrap();
    let cancel = AtomicBool::new(false);
    let result = download_update_with(&strict, &quick(), &info(&server.base, "good.sha256", 1), &exe, &cancel, &mut |_, _| {});
    assert!(result.is_err());
    assert!(!new_path(&exe).exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn download_resumes_after_dropped_connection() {
    // First request breaks after 100 000 bytes, the second one must ask for `bytes=100000-`.
    let server = start_release_server(sample_exe(), vec![Behavior::DropAfter(100_000)]);
    let dir = temp_dir("resume-drop");
    let exe = dir.join("TftCoaching.exe");
    let mut last = (0, 0);
    let new = download(&server, "good.sha256", &exe, &AtomicBool::new(false), &mut last).unwrap();
    assert_eq!(std::fs::read(&new).unwrap(), sample_exe());
    assert_eq!(last.0, sample_exe().len() as u64);
    let requests = server.exe_requests.lock().unwrap().clone();
    // Resumed with a Range from the bytes that did arrive (the server may buffer a little less).
    assert_eq!(requests.len(), 2);
    let from: u64 = requests[1].as_deref().unwrap().strip_prefix("bytes=").unwrap().strip_suffix('-').unwrap().parse().unwrap();
    assert!(from > 0 && from <= 100_000, "{from}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn download_aborts_stalled_connection_and_resumes() {
    // First response goes silent after 50 000 bytes for 10 s; the 1.5 s stall limit must cut it.
    let server = start_release_server(sample_exe(), vec![Behavior::StallAfter(50_000, 10)]);
    let dir = temp_dir("resume-stall");
    let exe = dir.join("TftCoaching.exe");
    let started = std::time::Instant::now();
    let new = download(&server, "good.sha256", &exe, &AtomicBool::new(false), &mut (0, 0)).unwrap();
    assert!(started.elapsed() < Duration::from_secs(8), "stall was not detected: {:?}", started.elapsed());
    assert_eq!(std::fs::read(&new).unwrap(), sample_exe());
    let requests = server.exe_requests.lock().unwrap().clone();
    // Resumed from whatever had arrived (the server's buffer may hold back the tail of the 50 000).
    assert_eq!(requests.len(), 2);
    let from: u64 = requests[1].as_deref().unwrap().strip_prefix("bytes=").unwrap().strip_suffix('-').unwrap().parse().unwrap();
    assert!(from > 0 && from <= 50_000, "{from}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn download_restarts_when_server_answers_200_to_a_range_request() {
    let server = start_release_server(sample_exe(), vec![Behavior::DropAfter(80_000), Behavior::IgnoreRange]);
    let dir = temp_dir("resume-200");
    let exe = dir.join("TftCoaching.exe");
    let new = download(&server, "good.sha256", &exe, &AtomicBool::new(false), &mut (0, 0)).unwrap();
    assert_eq!(std::fs::read(&new).unwrap(), sample_exe()); // no duplicated prefix
    assert_eq!(server.exe_requests.lock().unwrap().len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn download_gives_up_after_repeated_failures_and_removes_partial_file() {
    // Every attempt breaks before sending a byte: more than `max_retries` in a row → error.
    let server = start_release_server(sample_exe(), vec![Behavior::DropAfter(0); 10]);
    let dir = temp_dir("giveup");
    let exe = dir.join("TftCoaching.exe");
    let err = download(&server, "good.sha256", &exe, &AtomicBool::new(false), &mut (0, 0)).unwrap_err();
    assert!(!err.is::<Cancelled>());
    assert!(!new_path(&exe).exists());
    assert_eq!(server.exe_requests.lock().unwrap().len() as u32, quick().max_retries + 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn download_404_fails_at_once() {
    let server = start_release_server(sample_exe(), vec![]);
    let dir = temp_dir("404");
    let exe = dir.join("TftCoaching.exe");
    let mut missing = info(&server.base, "good.sha256", 1);
    missing.exe_url = format!("{}/missing.exe", server.base);
    let err = download_update_with(&plain_http(), &quick(), &missing, &exe, &AtomicBool::new(false), &mut |_, _| {}).unwrap_err();
    assert!(format!("{err:#}").contains("404"), "{err:#}");
    assert!(!new_path(&exe).exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cancel_aborts_download_and_removes_partial_new_file() {
    let server = start_release_server(sample_exe(), vec![]);
    let dir = temp_dir("cancel");
    let exe = dir.join("TftCoaching.exe");
    std::fs::write(&exe, b"running build").unwrap();
    let cancel = AtomicBool::new(false);
    let err = download_update_with(&plain_http(), &quick(), &info(&server.base, "good.sha256", 300_000), &exe, &cancel, &mut |done, _| {
        if done > 0 {
            cancel.store(true, Ordering::Relaxed);
        }
    })
    .unwrap_err();
    assert!(err.is::<Cancelled>(), "{err:#}");
    assert!(!new_path(&exe).exists());
    assert_eq!(std::fs::read(&exe).unwrap(), b"running build");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn swap_roll_back_and_cleanup() {
    let dir = temp_dir("swap");
    let exe = dir.join("TftCoaching.exe");
    std::fs::write(&exe, b"old build").unwrap();
    std::fs::write(new_path(&exe), b"new build").unwrap();
    std::fs::write(old_path(&exe), b"stale old").unwrap(); // left from an earlier update

    swap_in(&exe, &new_path(&exe)).unwrap();
    assert_eq!(std::fs::read(&exe).unwrap(), b"new build");
    assert_eq!(std::fs::read(old_path(&exe)).unwrap(), b"old build");
    assert!(!new_path(&exe).exists());

    // The new exe could not be started → old one back in place (rename based, no `.bad` left,
    // even when a stale `.bad` was lying around).
    std::fs::write(bad_path(&exe), b"stale bad").unwrap();
    roll_back(&exe).unwrap();
    assert_eq!(std::fs::read(&exe).unwrap(), b"old build");
    assert!(!old_path(&exe).exists() && !bad_path(&exe).exists());
    assert!(roll_back(&exe).is_err()); // nothing left to restore; exe untouched
    assert_eq!(std::fs::read(&exe).unwrap(), b"old build");

    // Swap fails half-way (no .new file) → the running exe is restored.
    assert!(swap_in(&exe, &new_path(&exe)).is_err());
    assert_eq!(std::fs::read(&exe).unwrap(), b"old build");
    assert!(!old_path(&exe).exists());

    // Next start after a successful update removes .old and stray .new / .bad.
    std::fs::write(new_path(&exe), b"new build").unwrap();
    swap_in(&exe, &new_path(&exe)).unwrap();
    std::fs::write(new_path(&exe), b"stray").unwrap();
    std::fs::write(bad_path(&exe), b"stray").unwrap();
    cleanup_after_update(&exe);
    assert!(!old_path(&exe).exists() && !new_path(&exe).exists() && !bad_path(&exe).exists());
    assert_eq!(std::fs::read(&exe).unwrap(), b"new build");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn verified_new_file_is_reused_without_downloading() {
    let server = start_release_server(sample_exe(), vec![]);
    let dir = temp_dir("reuse");
    let exe = dir.join("TftCoaching.exe");
    // A complete, matching `.new` from an earlier attempt: no request for the exe at all.
    std::fs::write(new_path(&exe), sample_exe()).unwrap();
    let mut last = (0, 0);
    let new = download(&server, "good.sha256", &exe, &AtomicBool::new(false), &mut last).unwrap();
    assert_eq!(std::fs::read(&new).unwrap(), sample_exe());
    assert!(server.exe_requests.lock().unwrap().is_empty());
    assert_eq!(last, (sample_exe().len() as u64, sample_exe().len() as u64));

    // A `.new` that does not match is replaced by a fresh download.
    std::fs::write(new_path(&exe), b"truncated").unwrap();
    let new = download(&server, "good.sha256", &exe, &AtomicBool::new(false), &mut (0, 0)).unwrap();
    assert_eq!(std::fs::read(&new).unwrap(), sample_exe());
    assert_eq!(server.exe_requests.lock().unwrap().len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn swap_reports_a_failed_restore_and_where_the_old_exe_is() {
    let dir = temp_dir("swap-restore-fail");
    let exe = dir.join("TftCoaching.exe");
    std::fs::write(&exe, b"old build").unwrap();
    std::fs::write(new_path(&exe), b"new build").unwrap();
    // Renaming `.new` into place and restoring `.old` both fail; only exe → `.old` works.
    let rename = |from: &std::path::Path, to: &std::path::Path| {
        if to == exe.as_path() { Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "locked")) } else { std::fs::rename(from, to) }
    };
    let err = swap_in_with(&exe, &new_path(&exe), &rename).unwrap_err();
    let text = format!("{err:#}");
    assert!(text.contains("không khôi phục được exe cũ") && text.contains(&old_path(&exe).display().to_string()), "{text}");
    assert_eq!(std::fs::read(old_path(&exe)).unwrap(), b"old build"); // still recoverable by hand
    let _ = std::fs::remove_dir_all(&dir);
}

/// A `<exe>.new` file (no `.exe` extension) must start by its full path; exit code and timeout
/// decide the outcome. `cmd.exe` stands in for the new build.
#[cfg(windows)]
#[test]
fn self_check_runs_extensionless_file_and_judges_exit_code_and_timeout() {
    use tft_core::app_update_install::run_self_check_with;
    let cmd = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32").join("cmd.exe");
    let dir = temp_dir("selfcheck");
    let exe = dir.join("TftCoaching.exe");
    let new = new_path(&exe); // TftCoaching.exe.new
    std::fs::copy(&cmd, &new).unwrap();

    run_self_check_with(&new, &["/c", "exit", "0"], Duration::from_secs(10)).unwrap();
    let err = run_self_check_with(&new, &["/c", "exit", "3"], Duration::from_secs(10)).unwrap_err();
    assert!(format!("{err:#}").contains("thất bại"), "{err:#}");
    // Never answers: killed at the timeout.
    let started = std::time::Instant::now();
    let err = run_self_check_with(&new, &["/c", "ping", "-n", "30", "127.0.0.1", ">nul"], Duration::from_millis(500)).unwrap_err();
    assert!(format!("{err:#}").contains("không phản hồi"), "{err:#}");
    assert!(started.elapsed() < Duration::from_secs(8));
    // Not an executable at all. A separate file: Windows may keep the image of the process
    // killed above locked for a moment, so overwriting `new` here fails now and then.
    let broken = dir.join("broken.exe.new");
    std::fs::write(&broken, b"not an exe").unwrap();
    assert!(run_self_check_with(&broken, &[], Duration::from_secs(5)).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

/// The parked new exe cannot be renamed away (a directory squats on the `.bad` name is not
/// possible to delete as a file): roll back must fail without losing the old build.
#[test]
fn roll_back_failure_keeps_old_build_recoverable() {
    let dir = temp_dir("rollback-fail");
    let exe = dir.join("TftCoaching.exe");
    std::fs::write(&exe, b"new build").unwrap();
    std::fs::write(old_path(&exe), b"old build").unwrap();
    // A non-empty directory named `<exe>.bad`: remove_file cannot clear it and rename onto it fails.
    std::fs::create_dir_all(bad_path(&exe)).unwrap();
    std::fs::write(bad_path(&exe).join("keep"), b"x").unwrap();
    assert!(roll_back(&exe).is_err());
    assert_eq!(std::fs::read(&exe).unwrap(), b"new build");
    assert_eq!(std::fs::read(old_path(&exe)).unwrap(), b"old build"); // still there for a manual restore
    let _ = std::fs::remove_dir_all(&dir);
}
