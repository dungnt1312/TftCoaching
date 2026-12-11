//! Self-update install: SHA-256 checks and the exe swap / roll-back / cleanup, in temp folders.

use tft_core::app_update_install::{cleanup_after_update, new_path, old_path, parse_sha256, roll_back, sha256_file, swap_in, verify_sha256};

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("tft-update-{tag}-{}", std::process::id()));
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

/// Local release server: `/app.exe` (exe bytes), `/good.sha256`, `/bad.sha256`.
fn start_release_server(exe: &'static [u8]) -> String {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let addr = format!("http://{}", server.server_addr().to_ip().unwrap());
    let good = sha256_hex(exe);
    std::thread::spawn(move || {
        for request in server.incoming_requests() {
            let body: Vec<u8> = match request.url() {
                "/app.exe" => exe.to_vec(),
                "/good.sha256" => format!("{}  app.exe\r\n", good.to_uppercase()).into_bytes(),
                "/bad.sha256" => format!("{}  app.exe\r\n", "0".repeat(64)).into_bytes(),
                _ => {
                    let _ = request.respond(tiny_http::Response::empty(404));
                    continue;
                }
            };
            let _ = request.respond(tiny_http::Response::from_data(body));
        }
    });
    addr
}

fn sha256_hex(bytes: &[u8]) -> String {
    let dir = temp_dir("hash");
    let file = dir.join("f");
    std::fs::write(&file, bytes).unwrap();
    let hex = sha256_file(&file).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    hex
}

/// `exe_size` = what the API reports; used for progress when the download has no Content-Length
/// (tiny_http sends large bodies chunked).
fn info(base: &str, sha: &str) -> tft_core::app_update_check::UpdateInfo {
    tft_core::app_update_check::UpdateInfo {
        version: "9.9.9".into(),
        notes_url: String::new(),
        exe_name: "app.exe".into(),
        exe_url: format!("{base}/app.exe"),
        exe_size: 300_000,
        sha256_url: format!("{base}/{sha}"),
    }
}

#[test]
fn download_verify_then_swap() {
    static NEW_EXE: &[u8] = &[7u8; 300_000];
    let base = start_release_server(NEW_EXE);
    let dir = temp_dir("download");
    let exe = dir.join("TftCoaching.exe");
    std::fs::write(&exe, b"running build").unwrap();

    // Hash mismatch → error, nothing left behind, running exe untouched.
    let err = tft_core::app_update_install::download_update(&info(&base, "bad.sha256"), &exe, &mut |_, _| {}).unwrap_err();
    assert!(format!("{err:#}").contains("SHA-256"), "{err:#}");
    assert!(!new_path(&exe).exists());
    assert_eq!(std::fs::read(&exe).unwrap(), b"running build");

    // Good hash → `<exe>.new` with progress reported up to the full size, then the swap.
    let mut last = (0, 0);
    let new = tft_core::app_update_install::download_update(&info(&base, "good.sha256"), &exe, &mut |done, total| last = (done, total)).unwrap();
    assert_eq!(new, new_path(&exe));
    assert_eq!(last, (NEW_EXE.len() as u64, NEW_EXE.len() as u64));
    swap_in(&exe, &new).unwrap();
    assert_eq!(std::fs::read(&exe).unwrap(), NEW_EXE);
    assert_eq!(std::fs::read(old_path(&exe)).unwrap(), b"running build");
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

    // The new exe could not be started → old one back in place.
    roll_back(&exe).unwrap();
    assert_eq!(std::fs::read(&exe).unwrap(), b"old build");
    assert!(!old_path(&exe).exists());
    assert!(roll_back(&exe).is_err()); // nothing left to restore; exe untouched
    assert_eq!(std::fs::read(&exe).unwrap(), b"old build");

    // Swap fails half-way (no .new file) → the running exe is restored.
    assert!(swap_in(&exe, &new_path(&exe)).is_err());
    assert_eq!(std::fs::read(&exe).unwrap(), b"old build");
    assert!(!old_path(&exe).exists());

    // Next start after a successful update removes .old and a stray .new.
    std::fs::write(new_path(&exe), b"new build").unwrap();
    swap_in(&exe, &new_path(&exe)).unwrap();
    std::fs::write(new_path(&exe), b"stray").unwrap();
    cleanup_after_update(&exe);
    assert!(!old_path(&exe).exists() && !new_path(&exe).exists());
    assert_eq!(std::fs::read(&exe).unwrap(), b"new build");
    let _ = std::fs::remove_dir_all(&dir);
}
