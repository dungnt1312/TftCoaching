//! System-wide hotkeys (work while TFT has focus), rebindable in Cài đặt > Phím tắt
//! (`hotkey_binding`, defaults Alt+Q / Alt+W):
//! - show / hide the app: bring it to the front for a quick lookup, press again to minimize it back.
//! - show / hide the always-on-top mini window of pinned comps.
//! A small thread owns the Win32 registrations and their message loop. The wanted bindings live in
//! a static (also the source of the labels the UI shows); changing them wakes the thread, which
//! re-registers and reports which ones another program already owns. Presses and those reports
//! reach the UI over a channel.

use crate::app_root::AppRoot;
use crate::hotkey_binding::{HotkeyAction, HotkeyBinding};
use gpui_kit::*;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// Wanted bindings, indexed by `HotkeyAction::index` (`None` = turned off).
static BINDINGS: Mutex<[Option<HotkeyBinding>; 2]> = Mutex::new([None, None]);
/// Nothing is registered while the settings window records a new combination: otherwise pressing
/// a current hotkey there would fire it instead of being recorded.
static SUSPENDED: AtomicBool = AtomicBool::new(false);
/// Win32 id of the hotkey thread (0 = not running: screenshot runs, other platforms).
static THREAD_ID: AtomicU32 = AtomicU32::new(0);

enum HotkeyEvent {
    Pressed(HotkeyAction),
    /// Outcome of a (re-)registration: per action, wanted but refused by Windows.
    Registered([bool; 2]),
}

fn bindings() -> [Option<HotkeyBinding>; 2] {
    *BINDINGS.lock().unwrap_or_else(|e| e.into_inner())
}

/// Text of the action's current binding ("Alt+Q") for tooltips; `None` when it is turned off.
pub fn label(action: HotkeyAction) -> Option<String> {
    bindings()[action.index()].map(|b| b.to_string())
}

/// Applies new bindings at once (no restart): the thread drops the old registrations and takes these.
pub fn set_bindings(new: [Option<HotkeyBinding>; 2]) {
    *BINDINGS.lock().unwrap_or_else(|e| e.into_inner()) = new;
    wake_thread();
}

/// See `SUSPENDED`.
pub fn set_suspended(suspended: bool) {
    if SUSPENDED.swap(suspended, Ordering::SeqCst) != suspended {
        wake_thread();
    }
}

#[cfg(windows)]
fn wake_thread() {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_APP};
    let id = THREAD_ID.load(Ordering::SeqCst);
    if id != 0 {
        let _ = unsafe { PostThreadMessageW(id, WM_APP, WPARAM(0), LPARAM(0)) };
    }
}

#[cfg(not(windows))]
fn wake_thread() {}

#[cfg(windows)]
fn spawn_hotkey_thread() -> async_channel::Receiver<HotkeyEvent> {
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::Input::KeyboardAndMouse::{HOT_KEY_MODIFIERS, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey};
    use windows::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, PM_NOREMOVE, PeekMessageW, WM_APP, WM_HOTKEY};
    let (tx, rx) = async_channel::unbounded();
    std::thread::Builder::new()
        .name("global-hotkeys".into())
        .spawn(move || unsafe {
            let mut msg = MSG::default();
            // Creates this thread's message queue, so a wake-up posted from now on is not lost.
            let _ = PeekMessageW(&mut msg, None, WM_APP, WM_APP, PM_NOREMOVE);
            THREAD_ID.store(GetCurrentThreadId(), Ordering::SeqCst);
            // Win32 hotkey id = action index + 1.
            let mut registered = [false; 2];
            let apply = |registered: &mut [bool; 2]| {
                let wanted = if SUSPENDED.load(Ordering::SeqCst) { [None, None] } else { bindings() };
                for (i, on) in registered.iter_mut().enumerate() {
                    if std::mem::take(on) {
                        let _ = UnregisterHotKey(None, i as i32 + 1);
                    }
                }
                for (i, binding) in wanted.iter().enumerate() {
                    if let Some(b) = binding {
                        registered[i] = RegisterHotKey(None, i as i32 + 1, HOT_KEY_MODIFIERS(b.win32_modifiers()) | MOD_NOREPEAT, b.win32_vk()).is_ok();
                    }
                }
                let failed = [0, 1].map(|i| wanted[i].is_some() && !registered[i]);
                tx.send_blocking(HotkeyEvent::Registered(failed)).is_ok()
            };
            if !apply(&mut registered) {
                return;
            }
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let alive = match msg.message {
                    WM_APP => apply(&mut registered),
                    WM_HOTKEY => match HotkeyAction::ALL.get(msg.wParam.0.wrapping_sub(1)) {
                        Some(&action) => tx.send_blocking(HotkeyEvent::Pressed(action)).is_ok(),
                        None => true,
                    },
                    _ => true,
                };
                if !alive {
                    break;
                }
            }
        })
        .ok();
    rx
}

#[cfg(not(windows))]
fn spawn_hotkey_thread() -> async_channel::Receiver<HotkeyEvent> {
    async_channel::unbounded().1
}

/// Applies every hotkey press, and shows registration failures in the settings window, for as
/// long as the root view lives.
pub fn listen(window: &mut Window, cx: &mut Context<AppRoot>) {
    let rx = spawn_hotkey_thread();
    cx.spawn_in(window, async move |this, cx| {
        while let Ok(event) = rx.recv().await {
            let applied = this.update_in(cx, |root, window, cx| match event {
                HotkeyEvent::Pressed(HotkeyAction::ToggleApp) => root.toggle_main_window(window, cx),
                HotkeyEvent::Pressed(HotkeyAction::TogglePinned) => root.toggle_pinned_window(cx),
                HotkeyEvent::Registered(failed) => root.settings.update(cx, |view, cx| view.set_hotkey_failed(failed, cx)),
            });
            if applied.is_err() {
                break;
            }
        }
    })
    .detach();
}
