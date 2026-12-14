//! Keeps the pinned mini window exactly as tall as its content (strip ↔ strip + detail), so it
//! never covers more of the game than it needs.
//!
//! The view measures its content in `on_children_prepainted` and calls `fit_size`. The resize
//! is posted to the foreground executor (never inside a frame: the native call re-enters the
//! window proc). On Windows we call `SetWindowPos` ourselves with `SWP_NOACTIVATE`: GPUI's own
//! `Window::resize` omits it and would pull focus away from the game.

use gpui_kit::*;
use std::cell::Cell;
use std::rc::Rc;

/// Content height (logical px) → window client height: whole pixels, never below `min_h`.
pub fn target_height(content_h: f32, min_h: f32) -> f32 {
    content_h.ceil().max(min_h)
}

/// Resizes the window's client area to `width`×`height` logical px unless it already has that
/// size or the same resize is still pending (`last_request`, keyed by size).
pub fn fit_size(width: f32, height: f32, last_request: &Rc<Cell<(f32, f32)>>, window: &Window, cx: &App) {
    let current = window.viewport_size();
    let matches = (f32::from(current.height) - height).abs() < 1. && (f32::from(current.width) - width).abs() < 1.;
    if matches || last_request.get() == (width, height) {
        return;
    }
    last_request.set((width, height));
    let scale = window.scale_factor();
    let request = last_request.clone();
    #[cfg(windows)]
    let target = native::hwnd_of(window);
    #[cfg(not(windows))]
    let target: Option<isize> = None; // other platforms: the window keeps its size
    cx.foreground_executor()
        .spawn(async move {
            #[cfg(windows)]
            if let Some(hwnd) = target {
                native::resize_client(hwnd, width * scale, height * scale);
            }
            #[cfg(not(windows))]
            let _ = (target, width, scale);
            // Allow a later request for this same size (e.g. after the user resized it back).
            request.set((0., 0.));
        })
        .detach();
}

#[cfg(windows)]
mod native {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClientRect, GetWindowRect, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SetWindowPos,
    };

    /// Raw HWND as an integer (sendable into the deferred task).
    pub fn hwnd_of(window: &gpui_kit::Window) -> Option<isize> {
        let handle = HasWindowHandle::window_handle(window).ok()?;
        match handle.as_raw() {
            RawWindowHandle::Win32(raw) => Some(raw.hwnd.get()),
            _ => None,
        }
    }

    /// Sets the client area to `w`×`h` device px, keeping position, z-order and focus.
    pub fn resize_client(hwnd: isize, w: f32, h: f32) {
        let hwnd = HWND(hwnd as *mut core::ffi::c_void);
        let (mut outer, mut client) = (RECT::default(), RECT::default());
        // SAFETY: hwnd belongs to a window of this (UI) thread; a closed window just makes the
        // calls fail, which is ignored.
        unsafe {
            if GetWindowRect(hwnd, &mut outer).is_err() || GetClientRect(hwnd, &mut client).is_err() {
                return;
            }
            // Non-client frame (0 for this frameless popup, but stay exact).
            let frame_w = (outer.right - outer.left) - (client.right - client.left);
            let frame_h = (outer.bottom - outer.top) - (client.bottom - client.top);
            let _ = SetWindowPos(
                hwnd,
                None,
                0,
                0,
                w.round() as i32 + frame_w,
                h.round() as i32 + frame_h,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::target_height;

    #[test]
    fn target_height_rounds_up_and_keeps_the_bar_visible() {
        assert_eq!(target_height(287.2, 30.), 288.);
        assert_eq!(target_height(300., 30.), 300.);
        assert_eq!(target_height(0., 30.), 30.);
    }
}
