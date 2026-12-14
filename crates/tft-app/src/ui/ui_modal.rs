//! The one modal frame of the app: scrim, panel, header and close button. Every modal (comp / entity
//! detail, open match, augment, team builder, settings, quick search) is built from these pieces and
//! mounted by `AppRoot` inside its main content area (the page column). The sidebar and the AI chat sit beside that
//! area, so no modal can ever cover them.

use super::ui_button::{ButtonSize, IconButtonVariant, ui_icon_button};
use crate::design_tokens::{radius, text_size, tokens};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

/// Horizontal padding of the header and of every block below it.
pub const MODAL_PAD_X: f32 = 20.;
/// Side of the picture / mark in front of the title.
pub const MODAL_LEAD: f32 = 44.;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ModalSize {
    /// Full details with tabs or a board: fixed height, so switching tabs never moves the frame.
    Large,
    /// Short content: as tall as its content.
    Medium,
}

/// Scrim over the main content area, panel centred. It blocks hover and wheel to the page below. Add
/// `.on_click` to close: GPUI only fires it for a press that also started on the scrim.
pub fn modal_layer(id: impl Into<ElementId>, cx: &App) -> Stateful<Div> {
    div().id(id).absolute().inset_0().flex().items_center().justify_center().bg(tokens(cx).scrim).occlude()
}

/// The bordered panel. Presses and clicks inside never reach the scrim.
pub fn modal_panel(id: impl Into<ElementId>, size: ModalSize, cx: &App) -> Stateful<Div> {
    let tk = tokens(cx);
    let panel = v_flex()
        .id(id)
        .w(relative(0.94))
        .overflow_hidden()
        .rounded(px(radius::LG))
        .border_1()
        .border_color(tk.border_strong)
        .bg(tk.surface_raised)
        .text_color(tk.text)
        .shadow_lg()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(|_, _, cx| cx.stop_propagation());
    match size {
        ModalSize::Large => panel.max_w(px(1160.)).h(relative(0.92)),
        ModalSize::Medium => panel.max_w(px(780.)).max_h(relative(0.92)),
    }
}

/// Title text of a modal header.
pub fn modal_title(text: impl Into<SharedString>) -> Div {
    div().min_w_0().text_size(px(text_size::title())).line_height(px(text_size::scaled(26.))).font_weight(FontWeight::BOLD).child(text.into())
}

/// Muted one-line text under the title.
pub fn modal_subtitle(text: impl Into<SharedString>, cx: &App) -> Div {
    div().truncate().text_size(px(text_size::caption())).text_color(tokens(cx).text_secondary).child(text.into())
}

/// Round ✕ with the "Đóng (Esc)" tooltip; add `.on_click`.
pub fn modal_close_button(id: impl Into<ElementId>, cx: &App) -> Stateful<Div> {
    ui_icon_button(id, "close", IconButtonVariant::Ghost, ButtonSize::Md, false, false, cx).tooltip(|window, cx| Tooltip::new("Đóng (Esc)").build(window, cx))
}

/// Header row: picture, title over its detail line, actions, ✕. With little room the actions wrap
/// below the title; the ✕ always stays in the top-right corner.
pub fn modal_header(lead: Option<AnyElement>, title: impl IntoElement, detail: Option<AnyElement>, actions: Option<AnyElement>, close: Stateful<Div>, cx: &App) -> Div {
    let heading = h_flex()
        .flex_1()
        .min_w(px(260.))
        .min_h(px(MODAL_LEAD))
        .items_center()
        .gap(px(12.))
        .children(lead)
        .child(v_flex().flex_1().min_w_0().gap(px(3.)).child(title).children(detail));
    h_flex()
        .flex_none()
        .items_start()
        .gap(px(12.))
        .px(px(MODAL_PAD_X))
        .py(px(14.))
        .border_b_1()
        .border_color(tokens(cx).border)
        .child(h_flex().flex_1().min_w_0().flex_wrap().items_center().gap_x(px(12.)).gap_y(px(8.)).child(heading).children(actions))
        // As tall as the first row, so the ✕ lines up with the actions.
        .child(div().flex().flex_none().h(px(MODAL_LEAD)).items_center().child(close))
}
