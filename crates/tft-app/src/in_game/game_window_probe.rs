//! Win32 side of the in-game mode: is a TFT match running (the League game client's window,
//! class `RiotWindowClass`, exists only during a match; the lobby client is a different
//! window), and moving the main window around it without the re-entrancy of doing it inside a
//! GPUI update (callers post these to the foreground executor).

/// A rectangle in physical screen pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PxRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl PxRect {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }

    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }

    pub fn intersects(&self, other: &PxRect) -> bool {
        self.left < other.right && other.left < self.right && self.top < other.bottom && other.top < self.bottom
    }

    /// A `w`×`h` rectangle centered in `self`, shrunk to at most 90 % of it.
    pub fn centered(&self, w: i32, h: i32) -> PxRect {
        let w = w.min(self.width() * 9 / 10).max(1);
        let h = h.min(self.height() * 9 / 10).max(1);
        let left = self.left + (self.width() - w) / 2;
        let top = self.top + (self.height() - h) / 2;
        PxRect { left, top, right: left + w, bottom: top + h }
    }
}

#[cfg(windows)]
mod imp {
    use super::PxRect;
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GetWindowPlacement, GetWindowRect, HWND_NOTOPMOST, HWND_TOPMOST, SW_SHOWMINNOACTIVE, SW_SHOWMAXIMIZED, SW_SHOWNORMAL,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPlacement, SetWindowPos, WINDOWPLACEMENT, WPF_RESTORETOMAXIMIZED,
    };
    use windows::core::w;

    /// Saved main-window placement (normal rect + maximized) to put back after the match.
    #[derive(Clone, Copy)]
    pub struct Placement(WINDOWPLACEMENT);

    impl Placement {
        /// Where the window is when not minimized / maximized (screen px, work-area based).
        pub fn normal_rect(&self) -> PxRect {
            to_rect(self.0.rcNormalPosition)
        }
    }

    fn hwnd(raw: isize) -> HWND {
        HWND(raw as *mut core::ffi::c_void)
    }

    fn to_rect(r: RECT) -> PxRect {
        PxRect { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
    }

    /// The running match's window, if any (a tiny or empty window does not count).
    pub fn game_rect() -> Option<PxRect> {
        // SAFETY: plain lookups of a top-level window by class name.
        unsafe {
            let game = FindWindowW(w!("RiotWindowClass"), None).ok()?;
            let mut r = RECT::default();
            GetWindowRect(game, &mut r).ok()?;
            let rect = to_rect(r);
            (rect.width() >= 200 && rect.height() >= 200).then_some(rect)
        }
    }

    /// The window's current rectangle (screen px).
    pub fn window_rect(raw: isize) -> Option<PxRect> {
        let mut r = RECT::default();
        // SAFETY: raw is a live window of this process.
        unsafe { GetWindowRect(hwnd(raw), &mut r).ok()? };
        Some(to_rect(r))
    }

    pub fn save_placement(raw: isize) -> Option<Placement> {
        let mut wp = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        // SAFETY: wp is a correctly sized out struct.
        unsafe { GetWindowPlacement(hwnd(raw), &mut wp).ok()? };
        Some(Placement(wp))
    }

    /// After the match: the saved size / maximized state comes back, but the window stays
    /// minimized (no pop-up over the client); restoring it shows it as before the match.
    pub fn restore_placement_minimized(raw: isize, saved: Placement, topmost: bool) {
        let mut wp = saved.0;
        if wp.showCmd == SW_SHOWMAXIMIZED.0 as u32 {
            wp.flags |= WPF_RESTORETOMAXIMIZED;
        }
        wp.showCmd = SW_SHOWMINNOACTIVE.0 as u32;
        // SAFETY: raw is a live window of this process; wp came from GetWindowPlacement.
        unsafe {
            let _ = SetWindowPlacement(hwnd(raw), &wp);
            // Back to the user's own "always on top" choice.
            let after = if topmost { HWND_TOPMOST } else { HWND_NOTOPMOST };
            let _ = SetWindowPos(hwnd(raw), Some(after), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }

    /// Shows the window un-maximized at `rect`, above the (borderless) game.
    pub fn show_over_game(raw: isize, rect: PxRect) {
        let Some(Placement(mut wp)) = save_placement(raw) else { return };
        wp.flags = Default::default();
        wp.showCmd = SW_SHOWNORMAL.0 as u32;
        wp.rcNormalPosition = RECT { left: rect.left, top: rect.top, right: rect.right, bottom: rect.bottom };
        // SAFETY: raw is a live window of this process.
        unsafe {
            let _ = SetWindowPlacement(hwnd(raw), &wp);
            let _ = SetWindowPos(hwnd(raw), Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::PxRect;

    #[derive(Clone, Copy)]
    pub struct Placement;

    impl Placement {
        pub fn normal_rect(&self) -> PxRect {
            PxRect::default()
        }
    }

    pub fn game_rect() -> Option<PxRect> {
        None
    }
    pub fn window_rect(_raw: isize) -> Option<PxRect> {
        None
    }
    pub fn save_placement(_raw: isize) -> Option<Placement> {
        None
    }
    pub fn restore_placement_minimized(_raw: isize, _saved: Placement, _topmost: bool) {}
    pub fn show_over_game(_raw: isize, _rect: PxRect) {}
}

pub use imp::{Placement, game_rect, restore_placement_minimized, save_placement, show_over_game, window_rect};

pub use crate::window_drag_mover::raw_handle;

#[cfg(test)]
mod tests {
    use super::PxRect;

    const SCREEN: PxRect = PxRect { left: 0, top: 0, right: 1920, bottom: 1080 };

    #[test]
    fn centered_keeps_size_and_centers() {
        assert_eq!(SCREEN.centered(1300, 700), PxRect { left: 310, top: 190, right: 1610, bottom: 890 });
    }

    #[test]
    fn centered_shrinks_to_ninety_percent() {
        let small = PxRect { left: 100, top: 0, right: 1100, bottom: 600 };
        let r = small.centered(1300, 700);
        assert_eq!((r.width(), r.height()), (900, 540));
        assert_eq!((r.left, r.top), (150, 30));
    }

    #[test]
    fn intersects_only_when_overlapping() {
        let second = PxRect { left: 1920, top: 0, right: 3840, bottom: 1080 };
        assert!(!SCREEN.intersects(&second));
        assert!(SCREEN.intersects(&PxRect { left: 1800, top: 10, right: 2000, bottom: 50 }));
    }
}
