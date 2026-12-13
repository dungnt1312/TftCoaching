//! Dragging the small always-on-top windows (pinned comp strip, in-game launcher) by any of
//! their empty space. These windows are `WS_EX_NOACTIVATE` so a click never takes focus from the
//! game, and the OS caption drag (`WindowControlArea::Drag` → `HTCAPTION`) is unreliable on such
//! windows. Instead a mouse-down starts a short loop that follows the cursor (`GetCursorPos`) and
//! moves the window with `SWP_NOACTIVATE` until the primary mouse button is released, even when the
//! cursor outruns the window.

use gpui_kit::*;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

/// ~120 Hz: smooth enough while costing nothing between drags.
const STEP: Duration = Duration::from_millis(8);
/// Cursor travel (physical px) before a press counts as a drag rather than a click.
const THRESHOLD: i32 = 3;

/// Shared between a window's drag start and its click handlers: set once a press starts moving
/// the window, so the click that ends it is ignored (`take_dragged`); every press resets it.
#[derive(Clone, Default)]
pub struct DragFlag(Rc<Cell<bool>>);

impl DragFlag {
    /// Whether the press that just ended moved the window (resets the flag).
    pub fn take_dragged(&self) -> bool {
        self.0.replace(false)
    }
}

/// Starts following the cursor with `window` (call from a left mouse-down). `on_done(moved)` runs
/// once the button is released, e.g. to save the new position.
pub fn start_drag(window: &Window, flag: &DragFlag, cx: &mut App, on_done: impl FnOnce(bool, &mut App) + 'static) {
    flag.0.set(false);
    let Some(raw) = raw_handle(window) else { return };
    let Some((cursor0, origin0)) = native::cursor_and_origin(raw) else { return };
    let flag = flag.clone();
    // Which physical button is the primary one is decided once per press (left-handed setting).
    let button = primary_button_vk(native::buttons_swapped());
    cx.spawn(async move |cx| {
        let mut moved = false;
        // Ends when the button is up, the window is gone or the cursor can no longer be read.
        while native::button_down(button) && native::window_alive(raw) {
            cx.background_executor().timer(STEP).await;
            let Some(cursor) = native::cursor() else { break };
            let (dx, dy) = (cursor.0 - cursor0.0, cursor.1 - cursor0.1);
            if !moved && dx.abs() < THRESHOLD && dy.abs() < THRESHOLD {
                continue;
            }
            if !moved {
                // Set now: the click that ends this press is dispatched before the loop sees the
                // button go up.
                moved = true;
                flag.0.set(true);
            }
            native::move_window(raw, origin0.0 + dx, origin0.1 + dy);
        }
        cx.update(|cx| on_done(moved, cx));
    })
    .detach();
}

const VK_LBUTTON: i32 = 0x01;
const VK_RBUTTON: i32 = 0x02;

/// Virtual key of the button GPUI reports as `MouseButton::Left`: with swapped mouse buttons
/// (`SM_SWAPBUTTON`) the logical primary button is the physical right one, but
/// `GetAsyncKeyState` reads physical buttons.
fn primary_button_vk(swapped: bool) -> i32 {
    if swapped { VK_RBUTTON } else { VK_LBUTTON }
}

/// Raw Win32 handle of a GPUI window.
pub fn raw_handle(window: &Window) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(raw) => Some(raw.hwnd.get()),
        _ => None,
    }
}

#[cfg(windows)]
mod native {
    use windows::Win32::Foundation::{HWND, POINT, RECT};
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetCursorPos, GetSystemMetrics, GetWindowRect, IsWindow, SM_SWAPBUTTON, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos,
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

    pub fn cursor_and_origin(raw: isize) -> Option<((i32, i32), (i32, i32))> {
        let mut r = RECT::default();
        // SAFETY: raw is a live window of this process.
        unsafe { GetWindowRect(hwnd(raw), &mut r).ok()? };
        Some((cursor()?, (r.left, r.top)))
    }

    pub fn button_down(vk: i32) -> bool {
        // SAFETY: reads the async key state; the high bit means "down now".
        unsafe { GetAsyncKeyState(vk) as u16 & 0x8000 != 0 }
    }

    /// Left-handed setting: the physical buttons are swapped.
    pub fn buttons_swapped() -> bool {
        // SAFETY: plain system metric query.
        unsafe { GetSystemMetrics(SM_SWAPBUTTON) != 0 }
    }

    pub fn window_alive(raw: isize) -> bool {
        // SAFETY: IsWindow accepts any handle value.
        unsafe { IsWindow(Some(hwnd(raw))).as_bool() }
    }

    pub fn move_window(raw: isize, x: i32, y: i32) {
        // SAFETY: raw is a live window of this process (a closed one just fails).
        unsafe {
            let _ = SetWindowPos(hwnd(raw), None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
}

#[cfg(not(windows))]
mod native {
    pub fn cursor() -> Option<(i32, i32)> {
        None
    }
    pub fn cursor_and_origin(_raw: isize) -> Option<((i32, i32), (i32, i32))> {
        None
    }
    pub fn button_down(_vk: i32) -> bool {
        false
    }
    pub fn buttons_swapped() -> bool {
        false
    }
    pub fn window_alive(_raw: isize) -> bool {
        false
    }
    pub fn move_window(_raw: isize, _x: i32, _y: i32) {}
}

#[cfg(test)]
mod tests {
    // Explicit imports: a glob would pull in `gpui_kit::*` and shadow `#[test]`.
    use super::{VK_LBUTTON, VK_RBUTTON, primary_button_vk};

    #[test]
    fn primary_button_follows_the_swap_setting() {
        assert_eq!(primary_button_vk(false), VK_LBUTTON);
        assert_eq!(primary_button_vk(true), VK_RBUTTON);
    }
}
