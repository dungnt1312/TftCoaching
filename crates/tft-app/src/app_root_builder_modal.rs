//! "Xếp đội hình" as a modal (it is no longer a page): `NavTarget::OpenBuilder` opens it over the
//! current page — the "Đội hình" page buttons, saved-team cards, the palette, "Mở trong Xếp đội
//! hình" on Mở khóa Smeech. The panel hosts the shared `BuilderScreen` entity (state kept between
//! openings); a comp opened from its suggestions shows the playbook on top of it.

use crate::app_root::AppRoot;
use crate::ui::ui_modal::{MODAL_PAD_X, ModalSize, modal_close_button, modal_header, modal_layer, modal_panel, modal_subtitle, modal_title};
use gpui_kit::*;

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
    pub(crate) fn render_builder_modal(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.builder_open {
            return None;
        }
        let close = modal_close_button("builder-modal-close", cx).on_click(cx.listener(|root, _, window, cx| root.close_builder(true, window, cx)));
        let hint = "Kéo tướng lên bàn, thêm trang bị, xem tộc/hệ kích hoạt và đội hình meta giống nhất. Lưu để xem lại ở \"Đội hình của tôi\".";
        let header = modal_header(None, modal_title("Xếp đội hình"), Some(modal_subtitle(hint, cx).into_any_element()), None, close, cx);
        let panel = modal_panel("builder-modal-panel", ModalSize::Large, cx)
            .child(header)
            .child(div().flex_1().min_h_0().px(px(MODAL_PAD_X)).py(px(12.)).child(self.screens.builder.clone()));
        Some(
            modal_layer("builder-modal-scrim", cx)
                .on_click(cx.listener(|root, _, window, cx| root.close_builder(true, window, cx)))
                .child(panel)
                .into_any_element(),
        )
    }
}
