//! Where the pinned window's hover card goes (`pinned_window_hover_card`), in screen pixels, and the
//! window calls that put it there without activating anything.

/// Gap between the overlay and the card, and from the card to the screen's edges.
const GAP: i32 = 6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Top-left corner of a card of `size`: never over the overlay when the screen has room. A strip
/// (shorter than the card) gets it below, else above, at the pointer; an expanded overlay gets it at
/// its right, else its left, level with the pointer.
pub fn card_position(strip: Rect, screen: Rect, cursor: (i32, i32), (w, h): (i32, i32)) -> (i32, i32) {
    let inside = |v: i32, len: i32, lo: i32, hi: i32| v.min(hi - GAP - len).max(lo + GAP);
    let x_free = inside(cursor.0, w, screen.left, screen.right);
    let y_free = inside(cursor.1, h, screen.top, screen.bottom);
    let below = strip.bottom + GAP;
    let above = strip.top - GAP - h;
    let right = strip.right + GAP;
    let left = strip.left - GAP - w;
    let beside = if right + w <= screen.right {
        Some((right, y_free))
    } else if left >= screen.left {
        Some((left, y_free))
    } else {
        None
    };
    let stacked = if below + h <= screen.bottom {
        Some((x_free, below))
    } else if above >= screen.top {
        Some((x_free, above))
    } else {
        None
    };
    let is_strip = strip.bottom - strip.top < h;
    let (first, second) = if is_strip { (stacked, beside) } else { (beside, stacked) };
    first.or(second).unwrap_or((x_free, y_free))
}

#[cfg(windows)]
pub mod native {
    use super::Rect;
    use windows::Win32::Foundation::{HWND, POINT, RECT};
    use windows::Win32::Graphics::Gdi::{ClientToScreen, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClientRect, GetCursorPos, GetSystemMetrics, GetWindowRect, HWND_TOPMOST, SET_WINDOW_POS_FLAGS, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SetWindowPos,
    };

    fn hwnd(raw: isize) -> HWND {
        HWND(raw as *mut core::ffi::c_void)
    }

    pub fn cursor() -> Option<(i32, i32)> {
        let mut p = POINT::default();
        // SAFETY: plain out-parameter call.
        unsafe { GetCursorPos(&mut p).ok()? };
        Some((p.x, p.y))
    }

    /// (outer rectangle, client rectangle) on the screen; `None` once the window is gone.
    fn rects(raw: isize) -> Option<(RECT, Rect)> {
        let (mut outer, mut client, mut origin) = (RECT::default(), RECT::default(), POINT::default());
        // SAFETY: out-parameter queries; a dead handle makes them fail.
        unsafe {
            GetWindowRect(hwnd(raw), &mut outer).ok()?;
            GetClientRect(hwnd(raw), &mut client).ok()?;
            ClientToScreen(hwnd(raw), &mut origin).ok().ok()?;
        }
        Some((outer, Rect { left: origin.x, top: origin.y, right: origin.x + client.right, bottom: origin.y + client.bottom }))
    }

    pub fn client_size(raw: isize) -> Option<(i32, i32)> {
        rects(raw).map(|(_, c)| (c.right - c.left, c.bottom - c.top))
    }

    /// The overlay's visible rectangle and the monitor it is on.
    pub fn strip_and_screen(raw: isize) -> Option<(Rect, Rect)> {
        let (_, client) = rects(raw)?;
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        // SAFETY: `info.cbSize` is set as the call requires.
        unsafe { GetMonitorInfoW(MonitorFromWindow(hwnd(raw), MONITOR_DEFAULTTONEAREST), &mut info).ok().ok()? };
        let m = info.rcMonitor;
        Some((client, Rect { left: m.left, top: m.top, right: m.right, bottom: m.bottom }))
    }

    fn set_pos(raw: isize, x: i32, y: i32, w: i32, h: i32, flags: SET_WINDOW_POS_FLAGS) {
        // SAFETY: a window of this process; a closed one just fails.
        unsafe {
            let _ = SetWindowPos(hwnd(raw), Some(HWND_TOPMOST), x, y, w, h, flags | SWP_NOACTIVATE);
        }
    }

    pub fn set_client_size(raw: isize, (w, h): (i32, i32)) {
        let Some((outer, client)) = rects(raw) else { return };
        let frame = ((outer.right - outer.left) - (client.right - client.left), (outer.bottom - outer.top) - (client.bottom - client.top));
        set_pos(raw, 0, 0, w + frame.0, h + frame.1, SWP_NOMOVE | SWP_NOZORDER);
    }

    /// Puts the client area's top-left corner at `(x, y)`, above other topmost windows.
    pub fn move_client_to(raw: isize, (x, y): (i32, i32)) {
        let Some((outer, client)) = rects(raw) else { return };
        set_pos(raw, x - (client.left - outer.left), y - (client.top - outer.top), 0, 0, SWP_NOSIZE);
    }

    /// Left of every monitor: still drawn (GPUI skips hidden windows), never seen.
    pub fn park(raw: isize) {
        let Some((outer, _)) = rects(raw) else { return };
        // SAFETY: plain metric queries.
        let (x, y) = unsafe { (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN)) };
        set_pos(raw, x - (outer.right - outer.left) - 400, y, 0, 0, SWP_NOSIZE | SWP_SHOWWINDOW);
    }
}

#[cfg(not(windows))]
pub mod native {
    use super::Rect;
    pub fn cursor() -> Option<(i32, i32)> {
        None
    }
    pub fn client_size(_raw: isize) -> Option<(i32, i32)> {
        None
    }
    pub fn strip_and_screen(_raw: isize) -> Option<(Rect, Rect)> {
        None
    }
    pub fn set_client_size(_raw: isize, _size: (i32, i32)) {}
    pub fn move_client_to(_raw: isize, _at: (i32, i32)) {}
    pub fn park(_raw: isize) {}
}

#[cfg(test)]
mod tests {
    use super::{GAP, Rect, card_position};

    const SCREEN: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };
    const CARD: (i32, i32) = (330, 400);

    fn strip(left: i32, top: i32, h: i32) -> Rect {
        Rect { left, top, right: left + 456, bottom: top + h }
    }

    #[test]
    fn strip_gets_the_card_below_then_above() {
        assert_eq!(card_position(strip(500, 100, 74), SCREEN, (600, 120), CARD), (600, 174 + GAP));
        assert_eq!(card_position(strip(500, 900, 74), SCREEN, (600, 920), CARD), (600, 900 - GAP - 400));
    }

    #[test]
    fn expanded_overlay_gets_the_card_beside_it() {
        assert_eq!(card_position(strip(500, 100, 430), SCREEN, (600, 300), CARD), (956 + GAP, 300));
        assert_eq!(card_position(strip(1400, 100, 430), SCREEN, (1500, 300), CARD), (1400 - GAP - 330, 300));
    }

    #[test]
    fn card_stays_on_the_overlays_screen() {
        assert_eq!(card_position(strip(1460, 100, 74), SCREEN, (1900, 120), CARD).0, 1920 - GAP - 330);
        let second = Rect { left: -1920, top: 0, right: 0, bottom: 1080 };
        assert_eq!(card_position(strip(-1900, 100, 74), second, (-1915, 120), CARD).0, -1920 + GAP);
    }
}
