//! Win32 side of the in-game mode: is a TFT match running (the League game client's window,
//! class `RiotWindowClass`, exists only during a match; the lobby client is a different
//! window), and moving the main window around it without the re-entrancy of doing it inside a
//! GPUI update (callers post these to the foreground executor). The decisions live in
//! `in_game_rules`.

use super::in_game_rules::{GameProbe, PxRect};

#[cfg(windows)]
mod imp {
    use super::{GameProbe, PxRect};
    use crate::in_game_mode::in_game_rules::{classify_game_rect, leave_show_cmd};
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GetWindowPlacement, GetWindowRect, HWND_NOTOPMOST, HWND_TOPMOST, IsIconic, SW_SHOWMAXIMIZED, SW_SHOWNORMAL, SWP_NOACTIVATE,
        SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SetForegroundWindow, SetWindowPlacement, SetWindowPos, ShowWindow, WINDOWPLACEMENT,
        WPF_RESTORETOMAXIMIZED,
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

    /// Looks at the game client's window: missing = no match; a minimized (alt-tabbed) or tiny
    /// one is still a match, just without a usable rect.
    pub fn probe_game() -> GameProbe {
        // SAFETY: plain lookups of a top-level window by class name.
        unsafe {
            let Ok(game) = FindWindowW(w!("RiotWindowClass"), None) else { return GameProbe::Gone };
            if IsIconic(game).as_bool() {
                return GameProbe::Hold;
            }
            let mut r = RECT::default();
            match GetWindowRect(game, &mut r) {
                Ok(()) => classify_game_rect(to_rect(r)),
                Err(_) => GameProbe::Hold,
            }
        }
    }

    /// The window's current rectangle (screen px).
    pub fn window_rect(raw: isize) -> Option<PxRect> {
        let mut r = RECT::default();
        // SAFETY: raw is a live window of this process.
        unsafe { GetWindowRect(hwnd(raw), &mut r).ok()? };
        Some(to_rect(r))
    }

    /// Whether the window is minimized right now.
    pub fn is_iconic(raw: isize) -> bool {
        // SAFETY: plain query of a window of this process.
        unsafe { IsIconic(hwnd(raw)).as_bool() }
    }

    pub fn save_placement(raw: isize) -> Option<Placement> {
        let mut wp = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        // SAFETY: wp is a correctly sized out struct.
        unsafe { GetWindowPlacement(hwnd(raw), &mut wp).ok()? };
        Some(Placement(wp))
    }

    /// After the match: the saved size / maximized state comes back. A minimized window stays
    /// minimized (no pop-up over the client); one the user is looking at stays visible.
    pub fn restore_placement(raw: isize, saved: Placement, topmost: bool) {
        let mut wp = saved.0;
        let was_maximized = wp.showCmd == SW_SHOWMAXIMIZED.0 as u32;
        let iconic = is_iconic(raw);
        wp.showCmd = leave_show_cmd(iconic, wp.showCmd);
        if iconic && was_maximized {
            wp.flags |= WPF_RESTORETOMAXIMIZED;
        }
        // SAFETY: raw is a live window of this process; wp came from GetWindowPlacement.
        unsafe {
            let _ = SetWindowPlacement(hwnd(raw), &wp);
            // Back to the user's own "always on top" choice.
            let after = if topmost { HWND_TOPMOST } else { HWND_NOTOPMOST };
            let _ = SetWindowPos(hwnd(raw), Some(after), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }

    /// Shows the window un-maximized / un-minimized at the screen rect `rect`, above the
    /// (borderless) game, and takes the foreground. No input is synthesised (gpui's
    /// `activate_window` sends an Alt key press): the Alt+Q hotkey / the click that got us here
    /// grants this process the right to call `SetForegroundWindow`.
    pub fn show_over_game(raw: isize, rect: PxRect) {
        // SAFETY: raw is a live window of this process. `SetWindowPos` works in screen space (the
        // window placement would be workspace space, offset by the taskbar).
        unsafe {
            let _ = ShowWindow(hwnd(raw), SW_SHOWNORMAL);
            let _ = SetWindowPos(hwnd(raw), Some(HWND_TOPMOST), rect.left, rect.top, rect.width(), rect.height(), SWP_SHOWWINDOW);
            let _ = SetForegroundWindow(hwnd(raw));
        }
    }

    /// Gives the keyboard focus back to the game window (after the app hid itself over it).
    pub fn focus_game() {
        // SAFETY: plain lookup of a top-level window by class name, then a foreground request.
        unsafe {
            if let Ok(game) = FindWindowW(w!("RiotWindowClass"), None) {
                if !IsIconic(game).as_bool() {
                    let _ = SetForegroundWindow(game);
                }
            }
        }
    }

    /// Moves a window of this process to the screen position (px) without resizing or activating.
    pub fn move_window(raw: isize, x: i32, y: i32) {
        // SAFETY: raw is a live window of this process (a closed one just fails).
        unsafe {
            let _ = SetWindowPos(hwnd(raw), None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::{GameProbe, PxRect};

    #[derive(Clone, Copy)]
    pub struct Placement;

    impl Placement {
        pub fn normal_rect(&self) -> PxRect {
            PxRect::default()
        }
    }

    pub fn probe_game() -> GameProbe {
        GameProbe::Gone
    }
    pub fn window_rect(_raw: isize) -> Option<PxRect> {
        None
    }
    pub fn is_iconic(_raw: isize) -> bool {
        false
    }
    pub fn save_placement(_raw: isize) -> Option<Placement> {
        None
    }
    pub fn restore_placement(_raw: isize, _saved: Placement, _topmost: bool) {}
    pub fn show_over_game(_raw: isize, _rect: PxRect) {}
    pub fn focus_game() {}
    pub fn move_window(_raw: isize, _x: i32, _y: i32) {}
}

pub use imp::{Placement, focus_game, is_iconic, move_window, probe_game, restore_placement, save_placement, show_over_game, window_rect};

pub use crate::window_drag_mover::raw_handle;
