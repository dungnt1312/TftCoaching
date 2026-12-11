//! "Xếp đội hình" as a modal (it is no longer a page): `NavTarget::OpenBuilder` opens it over the
//! current page — the "Đội hình" page buttons, saved-team cards, the palette, "Mở trong Xếp đội
//! hình" on Mở khóa Smeech. The panel hosts the shared `BuilderScreen` entity (state kept between
//! openings); a comp opened from its suggestions shows the playbook on top of it.

use crate::app_root::AppRoot;
use crate::design_tokens::{HEADER_H, radius, text_size, tokens};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, button_icon, ui_button};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

const PANEL_MAX_W: f32 = 1500.;
const PANEL_W_SHARE: f32 = 0.96;

impl AppRoot {
    pub(crate) fn open_builder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A link from inside the playbook (e.g. on top of the builder) hands over to the builder.
        self.close_playbook(false, window, cx);
        self.builder_open = true;
        self.screens.builder.update(cx, |b, cx| b.focus_search(window, cx));
        cx.notify();
    }

    /// Closes the modal; `restore_focus` (Esc / ✕ / scrim) returns the keyboard to the page.
    pub(crate) fn close_builder(&mut self, restore_focus: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.builder_open {
            return;
        }
        self.builder_open = false;
        if restore_focus {
            self.screens.focus_search(self.page, window, cx);
        }
        cx.notify();
    }

    /// Scrim + large panel (title bar with ✕, the builder below), or nothing.
    pub(crate) fn render_builder_modal(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.builder_open {
            return None;
        }
        let tk = tokens(cx);
        let panel_w = (f32::from(window.viewport_size().width) * PANEL_W_SHARE).min(PANEL_MAX_W);
        let close = ui_button("builder-modal-close", ButtonVariant::Ghost, ButtonSize::Sm, true, false, cx)
            .child(button_icon("close", 16.))
            .on_click(cx.listener(|root, _, window, cx| root.close_builder(true, window, cx)));
        let header = h_flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .px(px(20.))
            .py(px(12.))
            .border_b_1()
            .border_color(tk.border)
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_size(px(text_size::headline())).font_weight(FontWeight::BOLD).child("Xếp đội hình"))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(text_size::caption()))
                            .text_color(tk.text_secondary)
                            .child("Kéo tướng lên bàn, thêm trang bị, xem tộc/hệ kích hoạt và đội hình meta giống nhất. Lưu để xem lại ở \"Đội hình của tôi\"."),
                    ),
            )
            .child(close);
        let panel = v_flex()
            .id("builder-modal-panel")
            .w(px(panel_w))
            .h(relative(0.94))
            .overflow_hidden()
            .rounded(px(radius::LG))
            .border_1()
            .border_color(tk.border_strong)
            .bg(tk.surface_raised)
            .text_color(tk.text)
            .shadow_lg()
            // A press inside (e.g. a champion drag released outside) must not count as a scrim click.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(header)
            .child(div().flex_1().min_h_0().px(px(16.)).py(px(12.)).child(self.screens.builder.clone()));
        Some(
            div()
                .id("builder-modal-scrim")
                .absolute()
                .top(px(HEADER_H))
                .left_0()
                .right_0()
                .bottom_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(tk.scrim)
                .occlude()
                .on_click(cx.listener(|root, _, window, cx| root.close_builder(true, window, cx)))
                .child(panel)
                .into_any_element(),
        )
    }
}
