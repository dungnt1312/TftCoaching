//! Lens-style 40px header: sidebar toggle, app name, quick-search box (Ctrl+K), data status, pin on top, refresh, theme, caption buttons.

use crate::app_root::AppRoot;
use crate::design_tokens::{HEADER_H, THEME_SWITCH_ENABLED, WINDOW_CONTROLS_W, radius, text_size, tokens};
use crate::shell::window_controls::render_window_controls;
use crate::ui::ui_badges::{Tone, ui_status};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, button_icon, ui_button};
use gpui_kit::component::{ActiveTheme as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::metatft_client;

impl AppRoot {
    /// (shown text, full text for the tooltip, tone). `narrow` shortens it for docked windows.
    fn data_status(&self, narrow: bool) -> (String, String, Tone) {
        let age = self.snapshot.as_ref().map(|s| {
            let minutes = metatft_client::now_ms().saturating_sub(s.fetched_at_ms) / 60_000;
            if minutes < 60 { format!("{minutes} phút") } else { format!("{} giờ", minutes / 60) }
        });
        if self.refreshing {
            return ("Đang tải…".into(), "Đang tải dữ liệu MetaTFT".into(), Tone::Info);
        }
        if let Some(error) = &self.error {
            let shown = match &age {
                Some(age) => format!("Lỗi tải · đang dùng dữ liệu {age} trước"),
                None => "Lỗi tải dữ liệu".into(),
            };
            return (shown, format!("{error}\n\nBấm để thử lại."), Tone::Danger);
        }
        match (&self.snapshot, age) {
            (Some(s), Some(age)) => {
                let icons = if self.icons_downloading { " · đang tải icon" } else { "" };
                let full = format!("Patch {} · {} đội hình · cập nhật {age} trước{icons}", s.patch, s.comps.len());
                let shown = if narrow { format!("{} · {age}", s.patch) } else { full.clone() };
                (shown, full, Tone::Success)
            }
            _ => ("Chưa có dữ liệu".into(), "Chưa có dữ liệu".into(), Tone::Neutral),
        }
    }

    pub(crate) fn render_header(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let is_dark = cx.theme().mode.is_dark();
        let narrow = f32::from(window.viewport_size().width) < 1100.;
        let (status, status_full, tone) = self.data_status(narrow);
        // Below this the app name gives its room to the search box and the data status.
        let tight = f32::from(window.viewport_size().width) < 900.;
        let failed = self.error.is_some() && !self.refreshing;
        let tip = |text: &'static str| move |window: &mut Window, cx: &mut App| gpui_kit::component::tooltip::Tooltip::new(text).build(window, cx);
        // Looks like an input; opens the command palette (same as Ctrl+K).
        let search_box = h_flex()
            .id("quick-search-trigger")
            .flex_1()
            .min_w(px(160.))
            .max_w(px(300.))
            .h(px(28.))
            .px(px(10.))
            .gap(px(8.))
            .items_center()
            .rounded(px(radius::MD))
            .bg(tk.fill_secondary)
            .text_color(tk.text_secondary)
            .text_size(px(text_size::caption()))
            .cursor_pointer()
            .hover(|s| s.bg(tk.fill_pressed))
            .child(button_icon("search", 14.))
            .child(div().flex_1().min_w_0().truncate().child("Tìm nhanh đội hình, tướng, đồ…"))
            .child(div().flex_none().text_size(px(text_size::micro())).child("Ctrl K"))
            .on_click(cx.listener(|root, _, window, cx| root.open_quick_search(window, cx)));
        h_flex()
            .id("app-header")
            .relative()
            .flex_none()
            .h(px(HEADER_H))
            .items_center()
            .gap(px(10.))
            .pl(px(8.))
            .pr(px(WINDOW_CONTROLS_W))
            .border_b_1()
            .border_color(tk.border)
            .bg(tk.surface)
            .child(
                ui_button("sidebar-toggle", ButtonVariant::Ghost, ButtonSize::Sm, true, false, cx)
                    .child(button_icon(if self.sidebar_collapsed { "sidebar-toggle-collapsed" } else { "sidebar-toggle" }, 16.))
                    .tooltip(tip("Thu gọn / mở thanh bên (Ctrl+B)"))
                    .on_click(cx.listener(|root, _, _, cx| root.toggle_sidebar(cx))),
            )
            .child(img("icons/tft/logo.png").flex_none().size(px(22.)).ml(px(2.)))
            .when(!tight, |d| d.child(div().flex_none().text_size(px(17.)).font_weight(FontWeight::BOLD).italic().whitespace_nowrap().child("TftCoaching")))
            .child(div().ml(px(8.)).flex_1().max_w(px(300.)).min_w(px(160.)).child(search_box))
            .child(div().h_full().flex_1().min_w(px(8.)).window_control_area(WindowControlArea::Drag))
            .child(
                div()
                    .id("data-status")
                    .max_w(px(380.))
                    // Shrinks (clipped) before it can slide under the search box.
                    .flex_shrink(1.)
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(ui_status(status, tone, cx))
                    .tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(status_full.clone()).build(window, cx))
                    .when(failed, |d| d.cursor_pointer().on_click(cx.listener(|root, _, window, cx| root.refresh(true, window, cx)))),
            )
            .child(
                h_flex()
                    .flex_none()
                    .gap(px(4.))
                    .pr(px(10.))
                    .child(
                        ui_button("chat-toggle", ButtonVariant::Ghost, ButtonSize::Sm, true, false, cx)
                            .when(self.prefs.chat_open, |d| d.text_color(tk.accent_text).bg(tk.fill_secondary))
                            .child(button_icon("sparkles", 16.))
                            .tooltip(tip("Trợ lý AI (Ctrl+L)"))
                            .on_click(cx.listener(|root, _, window, cx| root.toggle_chat(window, cx))),
                    )
                    .child(
                        ui_button("pin", ButtonVariant::Ghost, ButtonSize::Sm, true, false, cx)
                            .when(self.pinned, |d| d.text_color(tk.accent_text).bg(tk.fill_secondary))
                            .child(button_icon("pushpin", 15.))
                            .tooltip(tip("Ghim cửa sổ luôn nằm trên (Ctrl+P)"))
                            .on_click(cx.listener(|root, _, window, cx| root.toggle_pin(window, cx))),
                    )
                    .child(
                        ui_button("refresh", ButtonVariant::Ghost, ButtonSize::Sm, true, self.refreshing, cx)
                            .child(button_icon("refresh", 15.))
                            .tooltip(tip("Làm mới dữ liệu (Ctrl+R)"))
                            .when(!self.refreshing, |d| d.on_click(cx.listener(|root, _, window, cx| root.refresh(true, window, cx)))),
                    )
                    .child(
                        ui_button("settings", ButtonVariant::Ghost, ButtonSize::Sm, true, false, cx)
                            .when(self.settings_open, |d| d.text_color(tk.accent_text).bg(tk.fill_secondary))
                            .child(button_icon("settings", 15.))
                            .tooltip(tip("Cài đặt"))
                            .on_click(cx.listener(|root, _, window, cx| {
                                if root.settings_open {
                                    root.close_settings(window, cx)
                                } else {
                                    root.open_settings(crate::settings_view::SettingsSection::Appearance, window, cx)
                                }
                            })),
                    )
                    .when(THEME_SWITCH_ENABLED, |d| {
                        d.child(
                            ui_button("theme", ButtonVariant::Ghost, ButtonSize::Sm, true, false, cx)
                                .child(button_icon(if is_dark { "sun" } else { "moon" }, 16.))
                                .tooltip(tip("Đổi giao diện sáng / tối"))
                                .on_click(cx.listener(move |root, _, window, cx| root.set_dark(!is_dark, window, cx))),
                        )
                    }),
            )
            .child(render_window_controls(window, cx))
    }
}
