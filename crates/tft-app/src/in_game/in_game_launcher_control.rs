//! AppRoot side of the in-game launcher window: where it opens, opening it exactly once, closing
//! it and remembering where the user dragged it.

use super::in_game_launcher_window::{self, LAUNCHER_W, LauncherEvent, LauncherView};
use super::game_window_probe;
use super::in_game_rules::{PxRect, default_launcher_origin, should_reposition_launcher};
use crate::app_root::AppRoot;
use gpui_kit::*;

/// The launcher must stay this far inside a display to count as being on it (logical px).
const ON_DISPLAY_MARGIN: f32 = 20.;

impl AppRoot {
    /// Where the launcher opens (logical px) and on which display. The user's dragged spot is
    /// used only while it is on the game's monitor (the one this window is on when the match
    /// starts); otherwise it sits near the game's top-right corner, scaled for that monitor.
    pub(super) fn launcher_spot(&self, game: PxRect, window: &Window, cx: &App) -> (Point<Pixels>, Option<DisplayId>) {
        let game_display = window.display(cx).map(|d| d.id());
        if let Some([x, y]) = self.prefs.launcher_origin {
            if let Some(id) = crate::pinned_comps_window::display_holding((x, y), ON_DISPLAY_MARGIN, cx) {
                if game_display.is_none_or(|g| g == id) {
                    return (point(px(x), px(y)), Some(id));
                }
            }
        }
        let (x, y) = default_launcher_origin(game, window.scale_factor(), LAUNCHER_W);
        (point(px(x), px(y)), game_display)
    }

    /// Opens the launcher; a second call while it is open or opening does nothing.
    pub(super) fn open_launcher(&mut self, origin: Point<Pixels>, display_id: Option<DisplayId>, window: &mut Window, cx: &mut Context<Self>) {
        if self.in_game.launcher.is_some() || self.in_game.launcher_opening {
            return;
        }
        if self.in_game.launcher_view.is_none() {
            let view = cx.new(|_| LauncherView::default());
            self.in_game._launcher_events = Some(cx.subscribe_in(&view, window, |root, _, event: &LauncherEvent, window, cx| match event {
                LauncherEvent::ToggleApp => root.toggle_in_game_app(window, cx),
                LauncherEvent::Moved => root.remember_launcher_origin(cx),
            }));
            self.in_game.launcher_view = Some(view);
        }
        let Some(view) = self.in_game.launcher_view.clone() else { return };
        self.in_game.launcher_opening = true;
        let opening = cx.open_window(in_game_launcher_window::window_options(origin, display_id), move |window, _| {
            in_game_launcher_window::prepare(window);
            view
        });
        cx.spawn(async move |this, cx| {
            let result = opening.await;
            this.update(cx, |root, cx| {
                root.in_game.launcher_opening = false;
                match result {
                    // The match may have ended meanwhile.
                    Ok(handle) if root.in_game.active || crate::offscreen_capture_mode::enabled() => root.in_game.launcher = Some(handle.into()),
                    Ok(handle) => {
                        handle.update(cx, |_, window, _| window.remove_window()).ok();
                    }
                    Err(err) => eprintln!("Không mở được nút trong game: {err:#}"),
                }
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn close_launcher(&mut self, cx: &mut Context<Self>) {
        if let Some(handle) = self.in_game.launcher.take() {
            handle.update(cx, |_, window, _| window.remove_window()).ok();
        }
    }

    /// The game rect changed after the launcher got its default spot (the window first shows at
    /// its loading size, then goes borderless fullscreen): put the launcher at the default spot of
    /// the new rect, once. Never when the user has a saved spot.
    pub(super) fn reposition_launcher_for_new_game_rect(&mut self, game: PxRect, cx: &mut Context<Self>) {
        let state = &self.in_game;
        if !should_reposition_launcher(state.launcher_placed_for, game, self.prefs.launcher_origin.is_some(), state.launcher_repositioned) {
            return;
        }
        // Still opening: the next poll retries.
        let Some(handle) = state.launcher else { return };
        self.in_game.launcher_repositioned = true;
        self.in_game.launcher_placed_for = game;
        // Posted, like the drag mover: the native move must not run inside an update.
        cx.spawn(async move |_, cx| {
            let target = handle.update(cx, |_, window, _| {
                let scale = window.scale_factor();
                let (x, y) = default_launcher_origin(game, scale, LAUNCHER_W);
                (game_window_probe::raw_handle(window), (x * scale).round() as i32, (y * scale).round() as i32)
            });
            if let Ok((Some(raw), x, y)) = target {
                game_window_probe::move_window(raw, x, y);
            }
        })
        .detach();
    }

    /// Launcher dragged: open it there in the next matches too.
    pub(super) fn remember_launcher_origin(&mut self, cx: &mut Context<Self>) {
        let Some(handle) = self.in_game.launcher else { return };
        if let Ok(origin) = handle.update(cx, |_, window, _| window.bounds().origin) {
            self.prefs.launcher_origin = Some([f32::from(origin.x), f32::from(origin.y)]);
            self.save_prefs();
        }
    }
}
