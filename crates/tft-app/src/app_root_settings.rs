//! `AppRoot` side of the "Cài đặt" window: open / close, the scrim, and applying what the window
//! asks for (theme, font size, saved account / AI settings). The font scale is remembered in the UI
//! prefs and applied at start-up.

use crate::app_root::AppRoot;
use crate::design_tokens::{HEADER_H, text_size, tokens};
use crate::settings_view::{SettingsEvent, SettingsSection, SettingsView};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

impl AppRoot {
    /// The settings entity + its event wiring (called once from `AppRoot::new`).
    pub(crate) fn create_settings(window: &mut Window, cx: &mut Context<Self>) -> Entity<SettingsView> {
        let view = cx.new(|cx| SettingsView::new(window, cx));
        cx.subscribe_in(&view, window, |root, _, event: &SettingsEvent, window, cx| match event {
            SettingsEvent::Close => root.close_settings(window, cx),
            SettingsEvent::SetDark(dark) => root.set_dark(*dark, window, cx),
            SettingsEvent::SetFontScale(scale) => root.set_font_scale(*scale, window, cx),
            SettingsEvent::SetAutoUpdate(on) => root.set_auto_update(*on),
            SettingsEvent::CheckUpdateNow => root.start_update_check(true, cx),
            SettingsEvent::SetStartMenu(on) => root.set_start_menu_shortcut(*on, cx),
            SettingsEvent::SetHotkeys(hotkeys) => {
                root.prefs.hotkeys = hotkeys.clone();
                root.save_prefs();
                // Tooltips in every window name the hotkey.
                cx.refresh_windows();
            }
            SettingsEvent::Saved(settings) => {
                let settings = settings.clone();
                root.screens.chat.update(cx, |chat, cx| chat.apply_settings(settings, cx));
                // The owner may have changed: "Lịch sử của anh" reloads for the new account.
                if let Some(snapshot) = root.snapshot.clone() {
                    crate::player_history_cache::ensure_player_history(&snapshot.set_name, cx);
                }
            }
        })
        .detach();
        view
    }

    /// Opens the window on `section` with the live values.
    pub(crate) fn open_settings(&mut self, section: SettingsSection, window: &mut Window, cx: &mut Context<Self>) {
        let dark = cx.theme().mode.is_dark();
        let scale = text_size::font_scale();
        let hotkeys = self.prefs.hotkeys.clone();
        self.settings.update(cx, |view, cx| view.open(section, dark, scale, hotkeys, window, cx));
        self.settings_open = true;
        cx.notify();
    }

    pub(crate) fn close_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.settings_open {
            self.settings_open = false;
            // A recording left running would keep swallowing every key.
            self.settings.update(cx, |view, cx| view.cancel_hotkey_capture(cx));
            window.focus(&self.focus, cx);
            cx.notify();
        }
    }

    /// Cỡ chữ: applied app-wide at once and remembered.
    pub(crate) fn set_font_scale(&mut self, scale: f32, window: &mut Window, cx: &mut Context<Self>) {
        text_size::set_font_scale(scale);
        self.prefs.font_scale = Some(scale);
        self.save_prefs();
        window.refresh();
        // Other windows (pinned comps, overlay) follow on their next frame.
        cx.refresh_windows();
    }

    /// Scrim (below the title bar) + centred window, or nothing.
    pub(crate) fn render_settings(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.settings_open {
            return None;
        }
        Some(
            div()
                .id("settings-scrim")
                .absolute()
                .top(px(HEADER_H))
                .left_0()
                .right_0()
                .bottom_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(tokens(cx).scrim)
                .occlude()
                .on_click(cx.listener(|root, _, window, cx| root.close_settings(window, cx)))
                .child(self.settings.clone())
                .into_any_element(),
        )
    }
}
