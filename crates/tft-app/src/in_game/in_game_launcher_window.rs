//! The small launcher shown over the game instead of the big app window (MetaTFT's
//! "ingamecontroller"): a ⋮ grip to drag it and the app logo; clicking the logo (or Alt+Q)
//! shows / hides the app over the game. Topmost `PopUp`, never takes focus.

use crate::design_tokens::tokens;
use gpui_kit::component::h_flex;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::*;

pub const LAUNCHER_W: f32 = 58.;
pub const LAUNCHER_H: f32 = 44.;

/// Logo clicked: show / hide the app over the game.
pub struct ToggleApp;

pub struct LauncherView;

impl EventEmitter<ToggleApp> for LauncherView {}

impl Render for LauncherView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        h_flex()
            .size_full()
            .items_center()
            .border_1()
            .border_color(tk.border)
            .bg(tk.surface)
            .overflow_hidden()
            .child(
                div()
                    .flex_none()
                    .w(px(14.))
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(tk.text_secondary)
                    .window_control_area(WindowControlArea::Drag)
                    .child("⋮"),
            )
            .child(
                div()
                    .id("in-game-launcher")
                    .flex_1()
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(move |s| s.bg(tk.fill_secondary))
                    .child(img("icons/tft/logo.png").size(px(30.)))
                    .tooltip(|window, cx| Tooltip::new("Mở / ẩn TftCoaching (Alt+Q)").build(window, cx))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(ToggleApp))),
            )
    }
}

/// Window options of the launcher at `origin` (logical px).
pub fn window_options(origin: Point<Pixels>) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(origin, size(px(LAUNCHER_W), px(LAUNCHER_H))))),
        kind: WindowKind::PopUp,
        titlebar: None,
        focus: false,
        // Dev screenshots: created hidden, then shown off every monitor (`prepare`).
        show: !crate::offscreen_capture_mode::enabled(),
        is_movable: true,
        ..Default::default()
    }
}

/// Run on the new window: never activates on click; dev screenshots park it off-screen.
pub fn prepare(window: &Window) {
    crate::pinned_comps_window::apply_no_activate(window);
    if crate::offscreen_capture_mode::enabled() {
        // A hidden window starts at a default size: give it the launcher's (physical px).
        let scale = window.scale_factor();
        crate::offscreen_capture_mode::show_offscreen_sized(window, Some(((LAUNCHER_W * scale) as i32, (LAUNCHER_H * scale) as i32)));
    }
}
