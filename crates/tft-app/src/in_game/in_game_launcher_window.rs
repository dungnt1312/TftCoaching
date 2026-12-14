//! The small launcher shown over the game instead of the big app window (MetaTFT's
//! "ingamecontroller"): drag it from anywhere (⋮ marks it); clicking the logo (or Alt+Q)
//! shows / hides the app over the game. Topmost `PopUp`, never takes focus.

use crate::design_tokens::tokens;
use gpui_kit::component::h_flex;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::*;

pub const LAUNCHER_W: f32 = 58.;
pub const LAUNCHER_H: f32 = 44.;

pub enum LauncherEvent {
    /// Logo clicked: show / hide the app over the game.
    ToggleApp,
    /// Dragged to a new place (save it).
    Moved,
}

#[derive(Default)]
pub struct LauncherView {
    drag: crate::window_drag_mover::DragFlag,
}

impl EventEmitter<LauncherEvent> for LauncherView {}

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
            .id("in-game-launcher-frame")
            // Drags from anywhere (⋮ marks it); a press that did not move is a click on the logo.
            .on_mouse_down(MouseButton::Left, cx.listener(|view, _, window, cx| {
                let this = cx.entity().downgrade();
                crate::window_drag_mover::start_drag(window, &view.drag, cx, move |moved, cx| {
                    if moved {
                        this.update(cx, |_, cx| cx.emit(LauncherEvent::Moved)).ok();
                    }
                });
            }))
            .child(
                div()
                    .flex_none()
                    .w(px(14.))
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .text_color(tk.text_secondary)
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
                    .tooltip(|window, cx| {
                        let hotkey = crate::global_hotkey::label(crate::hotkey_binding::HotkeyAction::ToggleApp).map(|l| format!(" ({l})")).unwrap_or_default();
                        Tooltip::new(format!("Mở / ẩn TftCoaching{hotkey}")).build(window, cx)
                    })
                    .on_click(cx.listener(|view, _, _, cx| {
                        if !view.drag.take_dragged() {
                            cx.emit(LauncherEvent::ToggleApp);
                        }
                    })),
            )
    }
}

/// Window options of the launcher at `origin` (logical px) on the display that holds it:
/// without the display id GPUI would open a default-sized window on the primary monitor.
pub fn window_options(origin: Point<Pixels>, display_id: Option<DisplayId>) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(origin, size(px(LAUNCHER_W), px(LAUNCHER_H))))),
        display_id,
        kind: WindowKind::PopUp,
        titlebar: None,
        focus: false,
        // Dev screenshots: created hidden, then shown off every monitor (`prepare`).
        show: !crate::offscreen_capture_mode::enabled(),
        is_movable: true,
        is_resizable: false,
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
