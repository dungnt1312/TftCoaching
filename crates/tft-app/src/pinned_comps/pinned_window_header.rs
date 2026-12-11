//! Title strip of the pinned mini window: drag area (📌 title, pin count; collapsed it also shows
//! each pinned comp's tier badge), then collapse ˄/˅ and close × icon buttons.
//! Collapsed, this strip is the whole window: a small bar that stays out of the game's way.

use super::{HEADER_H, HOTKEY_LABEL, PinnedCompsEvent, PinnedCompsView};
use crate::comp_view_parts::tier_badge;
use crate::design_tokens::{text_size, tokens};
use crate::ui::ui_button::{ButtonSize, IconButtonVariant, button_icon, ui_icon_button};
use gpui_kit::component::h_flex;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

const BUTTON: f32 = 22.;

impl PinnedCompsView {
    pub(super) fn header(&self, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let collapsed = self.collapsed;
        // Tier badges of the pinned comps, so the collapsed bar still says what is pinned.
        let badges: Vec<Div> = match (&self.snapshot, collapsed) {
            (Some(snapshot), true) => self
                .pinned
                .iter()
                .filter_map(|id| snapshot.comps.iter().find(|c| &c.id == id))
                .map(|comp| tier_badge(comp.tier, 14.))
                .collect(),
            _ => Vec::new(),
        };
        let count = if self.pinned.is_empty() { String::new() } else { format!(" · {}", self.pinned.len()) };
        let toggle_tip = if collapsed { "Mở rộng" } else { "Thu gọn" };
        h_flex()
            .h(px(HEADER_H))
            .flex_none()
            .items_center()
            .pr(px(3.))
            .when(!collapsed, |d| d.border_b_1().border_color(tk.border))
            // Only the title part drags; the buttons stay clickable.
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .pl(px(8.))
                    .gap(px(5.))
                    .items_center()
                    .window_control_area(WindowControlArea::Drag)
                    .child(div().flex_none().text_color(tk.accent_text).child(button_icon("pushpin", 12.)))
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(text_size::micro()))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!("Đã ghim{count}")),
                    )
                    .children(badges),
            )
            .child(
                ui_icon_button("pinned-collapse", if collapsed { "chevron-down" } else { "chevron-up" }, IconButtonVariant::Ghost, ButtonSize::Sm, false, false, cx)
                    .size(px(BUTTON))
                    .tooltip(move |window, cx| Tooltip::new(toggle_tip).build(window, cx))
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.collapsed = !view.collapsed;
                        cx.notify();
                    })),
            )
            .child(
                ui_icon_button("pinned-close", "close", IconButtonVariant::Ghost, ButtonSize::Sm, false, false, cx)
                    .size(px(BUTTON))
                    .tooltip(|window, cx| Tooltip::new(format!("Ẩn ({HOTKEY_LABEL})")).build(window, cx))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(PinnedCompsEvent::Close))),
            )
    }
}
