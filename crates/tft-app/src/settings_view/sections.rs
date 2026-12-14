//! Bodies of the settings sections: one labelled row per setting (label + hint on the left of the
//! control, like the rest of the app's forms), a "Lưu" button where values are typed.

use super::{SettingsEvent, SettingsView};
use crate::design_tokens::{THEME_SWITCH_ENABLED, radius, text_size, tokens};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, button_icon, ui_button};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Riot servers (MetaTFT platform ids), same list as the player page.
const REGIONS: [&str; 13] = ["VN2", "KR", "JP1", "NA1", "EUW1", "EUN1", "SG2", "TW2", "OC1", "BR1", "LA1", "TR1", "ME1"];

/// Every fixed shortcut of the app (keep in step with `app_shortcuts.rs`); the two global hotkeys
/// are rebindable and drawn above this list by `hotkey_section`.
const SHORTCUTS: [(&str, &str); 12] = [
    ("Ctrl+K / Ctrl+F", "Tìm nhanh đội hình, tướng, đồ..."),
    ("Ctrl+1 … Ctrl+0", "Chuyển tới 10 trang đầu ở thanh bên"),
    ("Alt+1 … Alt+5", "Chuyển tab chi tiết đội hình"),
    ("Enter", "Mở / đóng chi tiết đội hình đang chọn"),
    ("Shift+Enter", "Mở cửa sổ Triển khai của đội hình đang chọn"),
    ("↑ / ↓", "Chọn đội hình trong danh sách"),
    ("Esc", "Đóng lớp trên cùng (tìm nhanh, cửa sổ, chi tiết)"),
    ("Alt+←", "Quay lại"),
    ("Ctrl+B", "Thu gọn / mở thanh bên"),
    ("Ctrl+L", "Mở / đóng Trợ lý AI"),
    ("Ctrl+P", "Ghim cửa sổ luôn nằm trên"),
    ("Ctrl+R", "Làm mới dữ liệu"),
];

/// One setting: label + hint on the left (fixed width), control on the right.
pub(super) fn setting_row(label: &str, hint: Option<&str>, control: impl IntoElement, cx: &App) -> Div {
    let tk = tokens(cx);
    h_flex()
        .items_start()
        .gap(px(16.))
        .child(
            v_flex()
                .flex_none()
                .w(px(170.))
                .gap(px(2.))
                .child(div().font_weight(FontWeight::MEDIUM).child(label.to_string()))
                .children(hint.map(|h| div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(h.to_string()))),
        )
        .child(div().flex_1().min_w_0().child(control))
}

/// Text field in the app's input style.
fn field(input: &Entity<InputState>, cx: &App) -> Div {
    div().rounded(px(radius::MD)).bg(tokens(cx).fill_secondary).child(Input::new(input).appearance(false).h(px(30.)).px(px(10.)))
}

fn section_heading(title: &str, cx: &App) -> Div {
    div().text_size(px(text_size::headline())).font_weight(FontWeight::SEMIBOLD).text_color(tokens(cx).text).child(title.to_string())
}

impl SettingsView {
    /// "Lưu" + the last save's result.
    fn save_row(&self, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        h_flex()
            .gap(px(10.))
            .items_center()
            .child(ui_button("settings-save", ButtonVariant::Primary, ButtonSize::Md, false, false, cx).child(button_icon("check", 15.)).child("Lưu").on_click(cx.listener(|this, _, _, cx| this.save(cx))))
            .children(self.note.clone().map(|(text, ok)| div().text_size(px(text_size::caption())).text_color(if ok { tk.success } else { tk.danger }).child(text)))
    }

    pub(super) fn appearance(&self, cx: &mut Context<Self>) -> Div {
        let dark = self.dark;
        let theme = h_flex()
            .gap(px(6.))
            .child(
                ui_button("settings-theme-dark", if dark { ButtonVariant::Selected } else { ButtonVariant::Secondary }, ButtonSize::Md, false, false, cx)
                    .child(button_icon("moon", 15.))
                    .child("Tối")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.dark = true;
                        cx.emit(SettingsEvent::SetDark(true));
                    })),
            )
            .child(
                ui_button("settings-theme-light", if !dark { ButtonVariant::Selected } else { ButtonVariant::Secondary }, ButtonSize::Md, false, false, cx)
                    .child(button_icon("sun", 15.))
                    .child("Sáng")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.dark = false;
                        cx.emit(SettingsEvent::SetDark(false));
                    })),
            );
        let sizes = h_flex().flex_wrap().gap(px(6.)).children(text_size::SCALES.into_iter().map(|(scale, label)| {
            let active = (self.font_scale - scale).abs() < 0.01;
            ui_button(SharedString::from(format!("settings-font-{label}")), if active { ButtonVariant::Selected } else { ButtonVariant::Secondary }, ButtonSize::Md, false, false, cx)
                // The "Aa" sample is drawn at that size, so the choice is visible before picking.
                .child(div().text_size(px((13. * scale).round())).font_weight(FontWeight::SEMIBOLD).child("Aa"))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.font_scale = scale;
                    cx.emit(SettingsEvent::SetFontScale(scale));
                }))
        }));
        let overlay_scale = crate::pinned_comps_window::overlay_scale();
        let overlay_sizes = h_flex().flex_wrap().gap(px(6.)).children(crate::pinned_comps_window::OVERLAY_SCALES.into_iter().map(|(scale, label)| {
            let active = (overlay_scale - scale).abs() < 0.01;
            ui_button(SharedString::from(format!("settings-overlay-{label}")), if active { ButtonVariant::Selected } else { ButtonVariant::Secondary }, ButtonSize::Md, false, false, cx)
                .child(label)
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(SettingsEvent::SetOverlayScale(scale))))
        }));
        let overlay_hint = format!("Cửa sổ đội hình đã ghim ({}). Đang mở thì đổi ngay.", crate::pinned_comps_window::HOTKEY_LABEL);
        v_flex()
            .gap(px(18.))
            .child(section_heading("Giao diện", cx))
            .when(THEME_SWITCH_ENABLED, |d| d.child(setting_row("Chủ đề", Some("Nút mặt trời / mặt trăng trên thanh tiêu đề cũng đổi được."), theme, cx)))
            .child(setting_row("Cỡ chữ", Some("Áp dụng cho toàn app, kể cả cửa sổ đội hình đã ghim."), sizes, cx))
            .child(setting_row("Cỡ overlay", Some(&overlay_hint), overlay_sizes, cx))
    }

    pub(super) fn account(&self, cx: &mut Context<Self>) -> Div {
        let regions = h_flex().flex_wrap().gap(px(4.)).children(REGIONS.into_iter().map(|r| {
            let active = self.region == r;
            ui_button(SharedString::from(format!("settings-region-{r}")), if active { ButtonVariant::Selected } else { ButtonVariant::Secondary }, ButtonSize::Sm, false, false, cx).child(r).on_click(cx.listener(move |this, _, _, cx| {
                this.region = r.to_string();
                cx.notify();
            }))
        }));
        v_flex()
            .gap(px(18.))
            .child(section_heading("Tài khoản của anh", cx))
            .child(setting_row("Riot ID", Some("Tên#TAG của anh. Dùng cho \"Lịch sử của anh\" trong chi tiết đội hình và cho Trợ lý AI."), field(&self.riot_input, cx), cx))
            .child(setting_row("Server", Some("Máy chủ của tài khoản trên."), regions, cx))
            .child(self.save_row(cx))
    }

    pub(super) fn ai(&self, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        v_flex()
            .gap(px(18.))
            .child(section_heading("Trợ lý AI", cx))
            .child(setting_row("Base URL", Some("Chuẩn OpenAI, tới /v1."), field(&self.base_url_input, cx), cx))
            .child(setting_row("Model", Some("Cần hỗ trợ gọi công cụ (tools); muốn gửi ảnh thì cần model đọc được ảnh."), field(&self.model_input, cx), cx))
            .child(setting_row("API key", Some("Chỉ lưu trên máy này, chỉ gửi tới địa chỉ ở trên."), field(&self.key_input, cx), cx))
            .child(div().text_size(px(text_size::caption())).text_color(tk.text_tertiary).child(
                "VD: https://api.openai.com/v1 · https://openrouter.ai/api/v1 · https://api.deepseek.com/v1 · Ollama: http://localhost:11434/v1 (không cần key).",
            ))
            .child(self.save_row(cx))
    }

    pub(super) fn shortcuts(&self, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        v_flex().gap(px(12.)).child(section_heading("Phím tắt", cx)).child(self.global_hotkeys(cx)).child(v_flex().children(SHORTCUTS.into_iter().map(|(keys, what)| {
            h_flex()
                .min_h(px(34.))
                .gap(px(16.))
                .items_center()
                .border_b_1()
                .border_color(tk.border)
                .child(
                    div()
                        .flex_none()
                        .w(px(170.))
                        .child(div().px(px(8.)).py(px(2.)).rounded(px(radius::MD)).border_1().border_color(tk.border).bg(tk.fill_secondary).text_size(px(text_size::caption())).font_weight(FontWeight::MEDIUM).child(keys)),
                )
                .child(div().flex_1().text_color(tk.text_secondary).child(what))
        })))
    }

    pub(super) fn data(&self, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let dir = tft_core::meta_cache_store::cache_dir();
        let shown = dir.display().to_string();
        v_flex()
            .gap(px(18.))
            .child(section_heading("Dữ liệu", cx))
            .child(setting_row(
                "Thư mục dữ liệu",
                Some("Bộ nhớ đệm MetaTFT, icon, cài đặt, đội hình đã lưu, lịch sử trò chuyện AI."),
                v_flex()
                    .gap(px(8.))
                    .items_start()
                    .child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(shown))
                    .child(ui_button("settings-open-data", ButtonVariant::Secondary, ButtonSize::Md, false, false, cx).child(button_icon("folder", 15.)).child("Mở thư mục").on_click(move |_, _, cx| cx.open_with_system(&dir))),
                cx,
            ))
            .child(self.start_menu_row(cx))
            .child(self.update_row(cx))
    }

    /// Phiên bản + "Tự kiểm tra bản cập nhật" + "Kiểm tra ngay" (see `app_update_ui`).
    fn update_row(&self, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let auto = gpui_kit::component::checkbox::Checkbox::new("settings-auto-update").label("Tự kiểm tra bản cập nhật").checked(self.auto_update).on_click(cx.listener(|this, checked: &bool, _, cx| {
            this.auto_update = *checked;
            cx.emit(SettingsEvent::SetAutoUpdate(*checked));
            cx.notify();
        }));
        let check = ui_button("settings-check-update", ButtonVariant::Secondary, ButtonSize::Md, false, false, cx).child(button_icon("refresh", 15.)).child("Kiểm tra ngay").on_click(cx.listener(|this, _, _, cx| {
            this.update_note = Some(("Đang kiểm tra…".into(), true));
            cx.emit(SettingsEvent::CheckUpdateNow);
            cx.notify();
        }));
        setting_row(
            "Cập nhật",
            Some(concat!("Đang dùng v", env!("CARGO_PKG_VERSION"), ". Khi mở app, tối đa 6 giờ một lần, app hỏi GitHub có bản mới không.")),
            v_flex()
                .gap(px(8.))
                .items_start()
                .child(auto)
                .child(h_flex().gap(px(10.)).items_center().child(check).children(self.update_note.clone().map(|(text, ok)| {
                    div().text_size(px(text_size::caption())).text_color(if ok { tk.text_secondary } else { tk.danger }).child(text)
                }))),
            cx,
        )
    }
}
