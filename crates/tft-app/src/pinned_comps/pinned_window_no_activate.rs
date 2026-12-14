//! Makes the pinned mini window click-through-for-focus: clicking or dragging it must never
//! steal keyboard focus / foreground from the game.
//!
//! Why `focus: false` is not enough: gpui-fast-windows answers `WM_MOUSEACTIVATE` with
//! `MA_ACTIVATE` unconditionally (events.rs, "eagerly activate"), so the first click would
//! activate the popup. We therefore
//!  1. add `WS_EX_NOACTIVATE` (DefWindowProc then also skips activation on the caption-drag
//!     `WM_NCLBUTTONDOWN` path and the move loop still works), and
//!  2. subclass the window proc (plain `GWLP_WNDPROC`, no comctl32 dependency) to answer
//!     `WM_MOUSEACTIVATE` with `MA_NOACTIVATE` before the backend sees it.
//!
//! `MA_NOACTIVATE` still delivers the mouse message itself, and the backend's mouse-down
//! handler only calls `SetCapture` (no `SetFocus` / `SetActiveWindow`), so button clicks work.
//! Residual risk: the backend's explicit `activate_window()` path (never called for this
//! window) would still activate it; and keyboard input is never routed here by design.

#[cfg(windows)]
mod imp {
    use gpui_kit::Window;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::sync::atomic::{AtomicIsize, Ordering};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        CallWindowProcW, GWL_EXSTYLE, HTCLIENT, HTTRANSPARENT, GWLP_WNDPROC, GetWindowLongPtrW, MA_NOACTIVATE, SetWindowLongPtrW, WM_DPICHANGED, WM_MOUSEACTIVATE, WM_NCHITTEST,
        WNDPROC, WS_EX_NOACTIVATE,
    };

    /// Original (gpui) window proc. Every GPUI window of this process shares one class proc (the
    /// pinned strip and the in-game launcher both use this), so a single slot is enough.
    static ORIGINAL_PROC: AtomicIsize = AtomicIsize::new(0);

    unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if msg == WM_MOUSEACTIVATE {
            return LRESULT(MA_NOACTIVATE as isize);
        }
        // No edge resizes these windows (they fit their content): GPUI calls the top 8 px of a
        // resizable window `HTTOP`, so a press there started an OS resize that fought with the
        // content fit and made the window jump.
        if msg == WM_NCHITTEST {
            // The hover card lets the pointer through: what is under it keeps the hover.
            let card = super::super::pinned_window_zoom::is_card(hwnd.0 as isize);
            return LRESULT(if card { HTTRANSPARENT as isize } else { HTCLIENT as isize });
        }
        // "Cỡ overlay": the pinned window lays itself out for a larger / smaller DPI.
        let wparam = if msg == WM_DPICHANGED {
            let dpi = super::super::pinned_window_zoom::zoomed_dpi(hwnd.0 as isize, (wparam.0 & 0xffff) as u32) as usize;
            WPARAM(dpi << 16 | dpi)
        } else {
            wparam
        };
        let original = ORIGINAL_PROC.load(Ordering::Acquire);
        // SAFETY: `original` was read from GWLP_WNDPROC of this window class, so it is a valid WNDPROC.
        let original: WNDPROC = unsafe { std::mem::transmute::<isize, WNDPROC>(original) };
        unsafe { CallWindowProcW(original, hwnd, msg, wparam, lparam) }
    }

    pub fn apply(window: &Window) {
        // Fully qualified: `Window` also has an inherent `window_handle()` (the GPUI handle).
        let Ok(handle) = HasWindowHandle::window_handle(window) else { return };
        let RawWindowHandle::Win32(raw) = handle.as_raw() else { return };
        let hwnd = HWND(raw.hwnd.get() as *mut core::ffi::c_void);
        // SAFETY: hwnd is this live window's handle, owned by the calling (UI) thread.
        unsafe {
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | WS_EX_NOACTIVATE.0 as isize);
            let proc_addr = proc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT as usize as isize;
            let current = GetWindowLongPtrW(hwnd, GWLP_WNDPROC);
            if current == proc_addr {
                return; // already subclassed
            }
            ORIGINAL_PROC.store(current, Ordering::Release);
            SetWindowLongPtrW(hwnd, GWLP_WNDPROC, proc_addr);
        }
    }
}

/// Never-activating window setup (see module docs). No-op off Windows.
#[cfg(windows)]
pub fn apply(window: &gpui_kit::Window) {
    imp::apply(window);
}

#[cfg(not(windows))]
pub fn apply(_window: &gpui_kit::Window) {}
