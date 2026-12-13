//! Cài đặt > Phím tắt > the two global hotkeys (`hotkey_binding`, `global_hotkey`): current
//! combination, "Đổi" (then press the new combination; Esc cancels), "Tắt" and "Mặc định", plus a
//! warning when Windows refused the combination because another program owns it.

use super::sections::setting_row;
use super::{SettingsEvent, SettingsView};
use crate::design_tokens::{radius, text_size, tokens};
use crate::hotkey_binding::{HotkeyAction, HotkeyBinding};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, ui_button};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

impl SettingsView {
    /// From `global_hotkey`: per action, the combination was refused by Windows.
    pub fn set_hotkey_failed(&mut self, failed: [bool; 2], cx: &mut Context<Self>) {
        self.hotkey_failed = failed;
        cx.notify();
    }

    /// Stops recording (Esc, "Hủy", leaving the section, closing the window) and gives the
    /// hotkeys back.
    pub fn cancel_hotkey_capture(&mut self, cx: &mut Context<Self>) {
        if self.hotkey_capture.take().is_some() {
            crate::global_hotkey::set_suspended(false);
        }
        self.hotkey_note = None;
        cx.notify();
    }

    /// "Đổi": the next valid combination pressed becomes the action's hotkey.
    fn start_hotkey_capture(&mut self, action: HotkeyAction, window: &mut Window, cx: &mut Context<Self>) {
        // The current hotkeys would fire (and never reach the app) instead of being recorded.
        crate::global_hotkey::set_suspended(true);
        let weak = cx.weak_entity();
        // An interceptor sees keys before the app's own shortcuts (Esc, Ctrl+K, ...) and keeps
        // them from running while recording.
        let recording = cx.intercept_keystrokes(move |event, _, cx| {
            weak.update(cx, |view, cx| view.on_capture_keystroke(&event.keystroke, cx)).ok();
            cx.stop_propagation();
        });
        self.hotkey_capture = Some((action, recording));
        self.hotkey_note = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn on_capture_keystroke(&mut self, keystroke: &Keystroke, cx: &mut Context<Self>) {
        let Some(action) = self.hotkey_capture.as_ref().map(|(action, _)| *action) else { return };
        let m = keystroke.modifiers;
        if keystroke.key == "escape" && !(m.control || m.alt || m.shift || m.platform) {
            return self.cancel_hotkey_capture(cx);
        }
        // Anything else that is not "modifier(s) + letter / digit / F1-F12" is ignored: keep waiting.
        if let Ok(binding) = HotkeyBinding::new(m.control, m.alt, m.shift, m.platform, &keystroke.key) {
            self.set_hotkey(action, Some(binding), cx);
        }
    }

    /// Applies at once (`None` = off) and has the owner remember it.
    fn set_hotkey(&mut self, action: HotkeyAction, binding: Option<HotkeyBinding>, cx: &mut Context<Self>) {
        if self.hotkeys.set(action, binding).is_err() {
            self.hotkey_note = Some((action, "Tổ hợp này đang dùng cho phím tắt còn lại.".into()));
            cx.notify();
            return;
        }
        self.hotkey_failed[action.index()] = false;
        // Before recording ends, so the old combination is not registered again in between.
        crate::global_hotkey::set_bindings(self.hotkeys.bindings());
        self.cancel_hotkey_capture(cx);
        cx.emit(SettingsEvent::SetHotkeys(self.hotkeys.clone()));
    }

    fn hotkey_row(&self, action: HotkeyAction, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let i = action.index();
        let binding = self.hotkeys.get(action);
        let capturing = self.hotkey_capture.as_ref().is_some_and(|(a, _)| *a == action);
        let (title, hint) = match action {
            HotkeyAction::ToggleApp => ("Gọi app lên / ẩn về game", "Trong trận: hiện / ẩn app đè lên game."),
            HotkeyAction::TogglePinned => ("Đội hình đã ghim", "Hiện / ẩn cửa sổ đội hình đã ghim."),
        };
        let shown: SharedString = match binding {
            _ if capturing => "Nhấn tổ hợp phím mới…".into(),
            Some(b) => b.to_string().into(),
            None => "Đã tắt".into(),
        };
        let chip = div()
            .px(px(8.))
            .py(px(2.))
            .rounded(px(radius::MD))
            .border_1()
            .border_color(if capturing { tk.accent_text } else { tk.border })
            .bg(tk.fill_secondary)
            .text_size(px(text_size::caption()))
            .font_weight(FontWeight::MEDIUM)
            .when(binding.is_none() || capturing, |d| d.text_color(tk.text_secondary))
            .child(shown);
        let button = |name: &str, label: &'static str, variant: ButtonVariant, disabled: bool, cx: &App| {
            ui_button(SharedString::from(format!("settings-hotkey-{name}-{i}")), variant, ButtonSize::Sm, false, disabled, cx).child(label)
        };
        let change = if capturing {
            button("change", "Hủy", ButtonVariant::Selected, false, cx).on_click(cx.listener(|this, _, _, cx| this.cancel_hotkey_capture(cx)))
        } else {
            button("change", "Đổi", ButtonVariant::Secondary, false, cx).on_click(cx.listener(move |this, _, window, cx| this.start_hotkey_capture(action, window, cx)))
        };
        let default = action.default_binding();
        let (is_off, is_default) = (binding.is_none(), binding == Some(default));
        let off = button("off", "Tắt", ButtonVariant::Secondary, is_off, cx).when(!is_off, |d| d.on_click(cx.listener(move |this, _, _, cx| this.set_hotkey(action, None, cx))));
        let reset = button("default", "Mặc định", ButtonVariant::Secondary, is_default, cx).when(!is_default, |d| d.on_click(cx.listener(move |this, _, _, cx| this.set_hotkey(action, Some(default), cx))));
        let line = |text: SharedString, color: Hsla| div().text_size(px(text_size::caption())).text_color(color).child(text);
        let note = self.hotkey_note.clone().filter(|(a, _)| *a == action).map(|(_, text)| text);
        let control = v_flex()
            .gap(px(6.))
            .child(h_flex().flex_wrap().gap(px(6.)).items_center().child(chip).child(change).child(off).child(reset))
            .when(capturing, |d| d.child(line("Giữ Ctrl, Alt, Shift hoặc Win rồi nhấn một chữ cái, chữ số hoặc F1–F12. Esc để hủy.".into(), tk.text_secondary)))
            .children(note.map(|text| line(text, tk.danger)))
            .when(self.hotkey_failed[i] && !is_off && !capturing, |d| d.child(line("Phím tắt này đang bị chương trình khác dùng. Hãy đổi sang tổ hợp khác.".into(), tk.warning)));
        setting_row(title, Some(hint), control, cx)
    }

    /// The editable block at the top of "Phím tắt".
    pub(super) fn global_hotkeys(&self, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        v_flex()
            .gap(px(14.))
            .pb(px(8.))
            .child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child("Phím tắt toàn cục: dùng được cả khi đang ở trong game. Đổi xong là có hiệu lực ngay."))
            .children(HotkeyAction::ALL.map(|action| self.hotkey_row(action, cx)))
    }
}
