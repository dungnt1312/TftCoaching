//! System-wide hotkeys (work while TFT has focus):
//! - Alt+Q: bring the app to the front for a quick lookup, press again to minimize it back.
//! - Alt+W: show / hide the always-on-top mini window of pinned comps.
//! A small thread owns the Win32 hotkey registrations and their message loop; presses reach the UI
//! over a channel. A key another program already owns is skipped with a log line.

use crate::app_root::AppRoot;
use gpui_kit::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hotkey {
    ToggleMainWindow,
    TogglePinnedWindow,
}

/// (Win32 hotkey id, key, label, action).
const HOTKEYS: [(i32, u8, &str, Hotkey); 2] = [(1, b'Q', "Alt+Q", Hotkey::ToggleMainWindow), (2, b'W', "Alt+W", Hotkey::TogglePinnedWindow)];

#[cfg(windows)]
fn spawn_hotkey_thread() -> async_channel::Receiver<Hotkey> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{MOD_ALT, MOD_NOREPEAT, RegisterHotKey};
    use windows::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY};
    let (tx, rx) = async_channel::unbounded();
    std::thread::Builder::new()
        .name("global-hotkeys".into())
        .spawn(move || unsafe {
            let mut registered = 0;
            for (id, key, label, _) in HOTKEYS {
                if RegisterHotKey(None, id, MOD_ALT | MOD_NOREPEAT, u32::from(key)).is_ok() {
                    registered += 1;
                } else {
                    eprintln!("Không đăng ký được phím tắt {label} (có thể app khác đang dùng)");
                }
            }
            if registered == 0 {
                return;
            }
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                if msg.message != WM_HOTKEY {
                    continue;
                }
                let Some(&(_, _, _, hotkey)) = HOTKEYS.iter().find(|(id, ..)| *id as usize == msg.wParam.0) else { continue };
                if tx.send_blocking(hotkey).is_err() {
                    break;
                }
            }
        })
        .ok();
    rx
}

#[cfg(not(windows))]
fn spawn_hotkey_thread() -> async_channel::Receiver<Hotkey> {
    async_channel::unbounded().1
}

/// Applies every hotkey press for as long as the root view lives.
pub fn listen(window: &mut Window, cx: &mut Context<AppRoot>) {
    let rx = spawn_hotkey_thread();
    cx.spawn_in(window, async move |this, cx| {
        while let Ok(hotkey) = rx.recv().await {
            let applied = this.update_in(cx, |root, window, cx| match hotkey {
                Hotkey::ToggleMainWindow => root.toggle_main_window(window, cx),
                Hotkey::TogglePinnedWindow => root.toggle_pinned_window(cx),
            });
            if applied.is_err() {
                break;
            }
        }
    })
    .detach();
}
