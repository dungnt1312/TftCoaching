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
    // The handle is deliberately leaked: the mutex must live as long as the process.
    let created = unsafe { CreateMutexW(None, false, w!("Local\\TftCoaching.SingleInstance")) };
    let already_running = created.is_ok() && unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    if already_running {
        focus_running_instance();
        std::process::exit(0);
    }
}

#[cfg(not(windows))]
pub fn ensure_single_instance() {}

/// Restores (if minimized) and fronts the running instance's main window; best effort.
#[cfg(windows)]
fn focus_running_instance() {
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, IsIconic, SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow};
    use windows::core::{HSTRING, PCWSTR};
    let title = HSTRING::from(MAIN_WINDOW_TITLE);
    unsafe {
        let Ok(hwnd) = FindWindowW(PCWSTR::null(), &title) else { return };
        let _ = ShowWindow(hwnd, if IsIconic(hwnd).as_bool() { SW_RESTORE } else { SW_SHOW });
        let _ = SetForegroundWindow(hwnd);
    }
}
