//! Cài đặt > Giao diện > Cỡ overlay: the pinned window drawn larger or smaller as a whole (icons,
//! text, gaps, hover cards), still sharp.
//!
//! GPUI has no window zoom, but it lays a window out by the DPI of its last `WM_DPICHANGED`. The
//! window's own proc (`pinned_window_no_activate`) multiplies that DPI by the chosen scale
//! (`zoomed_dpi`), so a move to a monitor of another DPI keeps the zoom; `apply` sends the message
//! for a new scale. The content then refits the window (`pinned_window_fit_height`).

use gpui_kit::App;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};

/// The choices offered in the settings: (scale, label).
pub const SCALES: [(f32, &str); 4] = [(0.85, "Nhỏ"), (1.0, "Vừa"), (1.15, "Lớn"), (1.3, "Rất lớn")];

/// Scale as f32 bits; 1.0 by default.
static SCALE: AtomicU32 = AtomicU32::new(0x3f80_0000);
/// The open pinned window and its hover-card window (0 = none): other windows sharing the proc are
/// not zoomed.
static WINDOW: AtomicIsize = AtomicIsize::new(0);
static CARD: AtomicIsize = AtomicIsize::new(0);

pub fn scale() -> f32 {
    f32::from_bits(SCALE.load(Ordering::Relaxed))
}

/// Remembers the scale (clamped to the offered range) and applies it to the window when open.
pub fn set_scale(scale: f32, cx: &App) {
    let scale = if scale.is_finite() { scale.clamp(SCALES[0].0, SCALES[SCALES.len() - 1].0) } else { 1. };
    SCALE.store(scale.to_bits(), Ordering::Relaxed);
    apply_later(cx);
}

/// The pinned window just opened (raw HWND): later `apply` calls and DPI changes are for it.
pub fn attach(hwnd: isize, cx: &App) {
    WINDOW.store(hwnd, Ordering::Relaxed);
    if scale() != 1. {
        apply_later(cx);
    }
}

/// Same for the hover-card window (`pinned_window_hover_card`).
pub fn attach_card(hwnd: isize, cx: &App) {
    CARD.store(hwnd, Ordering::Relaxed);
    if scale() != 1. {
        apply_later(cx);
    }
}

/// The hover-card window lets the pointer through to the overlay.
pub fn is_card(hwnd: isize) -> bool {
    hwnd != 0 && hwnd == CARD.load(Ordering::Relaxed)
}

/// `apply` as a task of its own: while an event handler or `cx.update` runs, GPUI holds the app and
/// drops the size change the message causes, so the open window would keep its old scale.
fn apply_later(cx: &App) {
    cx.foreground_executor().spawn(async {
        apply(WINDOW.load(Ordering::Relaxed));
        apply(CARD.load(Ordering::Relaxed));
    }).detach();
}

/// DPI the window must use when its monitor has `dpi`; unchanged for any other window.
pub fn zoomed_dpi(hwnd: isize, dpi: u32) -> u32 {
    if hwnd == WINDOW.load(Ordering::Relaxed) || is_card(hwnd) { scaled_dpi(dpi, scale()) } else { dpi }
}

fn scaled_dpi(dpi: u32, scale: f32) -> u32 {
    (dpi as f32 * scale).round() as u32
}

#[cfg(windows)]
fn apply(raw: isize) {
    use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, IsWindow, SendMessageW, WM_DPICHANGED};
    let hwnd = HWND(raw as *mut core::ffi::c_void);
    // SAFETY: plain queries on a handle that may be gone (checked), then a message this same (UI)
    // thread handles before `rect` goes out of scope.
    unsafe {
        let mut rect = RECT::default();
        if raw == 0 || !IsWindow(Some(hwnd)).as_bool() || GetWindowRect(hwnd, &mut rect).is_err() {
            return;
        }
        // GPUI reads the new scale with the next size change, so ask for a size that differs; the
        // content sets the exact one.
        rect.bottom += 1;
        let dpi = GetDpiForWindow(hwnd) as usize;
        SendMessageW(hwnd, WM_DPICHANGED, Some(WPARAM(dpi << 16 | dpi)), Some(LPARAM(&rect as *const RECT as isize)));
    }
}

#[cfg(not(windows))]
fn apply(_raw: isize) {}

#[cfg(test)]
mod tests {
    use super::{SCALES, scaled_dpi, zoomed_dpi};

    #[test]
    fn scales_start_small_and_include_the_default() {
        assert!(SCALES.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(SCALES.iter().any(|(s, _)| *s == 1.));
    }

    #[test]
    fn dpi_follows_the_scale_for_the_pinned_window_only() {
        assert_eq!(scaled_dpi(96, 1.3), 125);
        assert_eq!(scaled_dpi(144, 1.), 144);
        assert_eq!(zoomed_dpi(12345, 96), 96);
    }
}
