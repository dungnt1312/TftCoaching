//! Legacy `WindowChrome.tsx` WindowControls: three 42px Windows caption buttons (10×10 1px glyphs),
//! hover on Lens `fill-secondary` (close keeps the OS red). Hit-testing is native via `WindowControlArea`.

use crate::app_assets::AppIcon;
use crate::design_tokens::tokens;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub fn render_window_controls(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let tk = tokens(cx);
    let maximized = window.is_maximized();
    let focused = window.is_window_active();
    let idle_color = if focused { tk.text } else { tk.text_tertiary };
    let button = |id: &'static str, glyph: &'static str, area: WindowControlArea, close: bool| {
        div()
            .id(id)
            .flex()
            .w(px(42.))
            .h_full()
            .items_center()
            .justify_center()
            .text_color(idle_color)
            .window_control_area(area)
            .when(close, |d| d.hover(|s| s.bg(tk.window_close_hover).text_color(tk.white)).active(|s| s.bg(tk.window_close_active)))
            .when(!close, |d| d.hover(|s| s.bg(tk.window_control_hover).text_color(tk.text)).active(|s| s.bg(tk.window_control_active)))
            .child(Icon::from(AppIcon(glyph)).size(px(10.)))
    };
    h_flex()
        .absolute()
        .top_0()
        .right_0()
        .h_full()
        .child(button("win-min", "window-minimize", WindowControlArea::Min, false))
        .child(button("win-max", if maximized { "window-restore" } else { "window-maximize" }, WindowControlArea::Max, false))
        .child(button("win-close", "window-close", WindowControlArea::Close, true))
}
