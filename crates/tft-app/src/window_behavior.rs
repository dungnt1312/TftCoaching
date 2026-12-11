//! Main-window behaviour for quick alt-tab research: Alt+Q brings the app to the front (or
//! minimizes it when it already is), and an optional always-on-top pin keeps it beside the game.

use gpui_kit::*;

/// Alt+Q: focused → minimize (back to the game); otherwise restore + bring to front.
pub fn toggle_main_window(window: &mut Window) {
    if window.is_window_active() {
        window.minimize_window();
    } else {
        window.activate_window();
    }
}

/// Keeps the window above other windows (`true`) or back to normal stacking.
#[cfg(windows)]
pub fn set_always_on_top(window: &Window, on_top: bool) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos};
    // Fully qualified: `Window` also has an inherent `window_handle()` (the GPUI handle).
    let Ok(handle) = HasWindowHandle::window_handle(window) else { return };
    let RawWindowHandle::Win32(raw) = handle.as_raw() else { return };
    let hwnd = HWND(raw.hwnd.get() as *mut core::ffi::c_void);
    let after = if on_top { HWND_TOPMOST } else { HWND_NOTOPMOST };
    // SAFETY: hwnd is this live window's handle; flags only change z-order.
    unsafe {
        let _ = SetWindowPos(hwnd, Some(after), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

#[cfg(not(windows))]
pub fn set_always_on_top(_window: &Window, _on_top: bool) {}
