//! One app at a time: opening the app again brings the running window to the front and exits,
//! instead of starting a second copy (which would also fail to bind the bridge port and share the
//! same cache / prefs files). Runs with their own `TFT_CACHE_DIR` (off-screen captures, tests) are
//! separate configs and are always allowed.

/// Window title the running instance is found by (same as `TitlebarOptions::title` in `main`).
pub const MAIN_WINDOW_TITLE: &str = "TftCoaching";

/// Returns normally when this process may run; otherwise focuses the other instance and exits.
#[cfg(windows)]
pub fn ensure_single_instance() {
    use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::core::w;
    if std::env::var_os("TFT_CACHE_DIR").is_some() {
        return;
    }
    // Started by the self-updater: the old instance is quitting, so wait for it to release the
    // mutex (closing our handle each try, else the mutex never goes away) instead of exiting.
    let wait_for_old = std::env::var_os(UPDATED_FROM_ENV).is_some();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    loop {
        // The handle is deliberately leaked once acquired: the mutex must live as long as the process.
        let created = unsafe { CreateMutexW(None, false, w!("Local\\TftCoaching.SingleInstance")) };
        let already_running = created.is_ok() && unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        if !already_running {
            return;
        }
        if !wait_for_old {
            focus_running_instance();
            std::process::exit(0);
        }
        if std::time::Instant::now() >= deadline {
            // The old process outlived the wait. If it still shows a window it did not quit after
            // all: leave it as the one running app. If it has no window it is stuck shutting down;
            // exiting here would leave no app at all once it dies, so run anyway (the old one
            // cannot show anything any more).
            if focus_running_instance() {
                std::process::exit(0);
            }
            return;
        }
        if let Ok(handle) = created {
            let _ = unsafe { windows::Win32::Foundation::CloseHandle(handle) };
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}

/// Set by the self-updater on the new exe it starts (value: the old process id, for logs).
pub const UPDATED_FROM_ENV: &str = "TFT_UPDATED_FROM";

#[cfg(not(windows))]
pub fn ensure_single_instance() {}

/// Restores (if minimized) and fronts the running instance's main window; best effort.
/// Returns whether such a window exists.
#[cfg(windows)]
fn focus_running_instance() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, IsIconic, SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow};
    use windows::core::{HSTRING, PCWSTR};
    let title = HSTRING::from(MAIN_WINDOW_TITLE);
    unsafe {
        let Ok(hwnd) = FindWindowW(PCWSTR::null(), &title) else { return false };
        let _ = ShowWindow(hwnd, if IsIconic(hwnd).as_bool() { SW_RESTORE } else { SW_SHOW });
        let _ = SetForegroundWindow(hwnd);
        true
    }
}
