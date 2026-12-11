//! Render parts of the "Mở khóa Smeech" page: header, picker panel (left, `unlock_filters`) and
//! results (right, `unlock_result_cards`), each scrolling on its own. `SmeechUnlockScreen` (in
//! `smeech_unlock_screen.rs`) owns the state.

mod unlock_filters;
mod unlock_result_cards;

use super::SmeechUnlockScreen;
use crate::design_tokens::{text_size, tokens};
use crate::game_icons::{IconKind, game_icon};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

pub(super) fn render_page(this: &SmeechUnlockScreen, cx: &mut Context<SmeechUnlockScreen>) -> AnyElement {
    let tk = tokens(cx);
    let Some(snapshot) = this.snapshot.clone() else {
        return div().size_full().p(px(24.)).text_color(tk.text_secondary).child("Đang tải dữ liệu...").into_any_element();
    };
    let Some(goal) = this.goal.clone() else {
        return div()
            .size_full()
            .p(px(24.))
            .text_color(tk.text_secondary)
            .child("Mùa này không có tướng mở khóa bằng số tộc/hệ kích hoạt.")
            .into_any_element();
    };
    let header = h_flex()
        .flex_none()
        .items_center()
        .gap(px(12.))
        .child(game_icon(&snapshot, IconKind::Champion, &goal.unit, 40., cx))
        .child(
            v_flex()
                .gap(px(2.))
                .child(div().text_size(px(text_size::title())).font_weight(FontWeight::BOLD).child(format!("Mở khóa {}", snapshot.unit_name(&goal.unit))))
                .child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(format!(
                    "Cần cấp {} và {} tộc/hệ kích hoạt cùng lúc (không tính hệ duy nhất). Chọn tướng bạn đang có bên trái — đội gợi ý hiện bên phải.",
                    goal.level, goal.traits_needed
                ))),
        );
    v_flex()
        .size_full()
        .gap(px(12.))
        .child(header)
        .child(
            h_flex()
                .flex_1()
                .min_h_0()
                .gap(px(14.))
                .child(unlock_filters::render_picker_panel(this, &snapshot, &goal, cx))
                .child(unlock_result_cards::render_results_panel(this, &snapshot, &goal, cx)),
        )
        .into_any_element()
}
