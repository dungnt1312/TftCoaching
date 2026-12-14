//! Dữ liệu > "Start Menu": the checkbox behind `start_menu_shortcut`. It shows whether the shortcut
//! file exists, so one deleted by hand in Explorer reads as off.

use super::sections::setting_row;
use super::{SettingsEvent, SettingsView};
use crate::design_tokens::{text_size, tokens};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::v_flex;
use gpui_kit::*;

impl SettingsView {
    /// Real state after a change (`AppRoot::set_start_menu_shortcut`), with the error if it failed.
    pub fn set_start_menu_state(&mut self, exists: bool, error: Option<SharedString>, cx: &mut Context<Self>) {
        self.start_menu = exists;
        self.start_menu_error = error;
        cx.notify();
    }

    pub(super) fn start_menu_row(&self, cx: &mut Context<Self>) -> Div {
        let danger = tokens(cx).danger;
        let toggle = Checkbox::new("settings-start-menu").label("Có lối tắt trong Start Menu").checked(self.start_menu).on_click(cx.listener(|this, checked: &bool, _, cx| {
            this.start_menu = *checked;
            this.start_menu_error = None;
            cx.emit(SettingsEvent::SetStartMenu(*checked));
            cx.notify();
        }));
        setting_row(
            "Start Menu",
            Some("Để tìm \"TftCoaching\" bằng ô tìm kiếm của Windows."),
            v_flex()
                .gap(px(8.))
                .items_start()
                .child(toggle)
                .children(self.start_menu_error.clone().map(|text| div().text_size(px(text_size::caption())).text_color(danger).child(text))),
            cx,
        )
    }
}
