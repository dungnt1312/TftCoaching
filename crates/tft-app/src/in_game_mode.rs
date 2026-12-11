//! In-game mode, like MetaTFT: while a TFT match runs on the monitor the app is on, the big app
//! window steps aside (minimized) and a small launcher (logo) sits in the game's top-right
//! corner. The logo or Alt+Q shows the app as a centered ~1300×700 window above the game and
//! hides it again; the pinned comp window opens by itself when a comp is pinned. When the match
//! ends the launcher closes and the app gets its previous size back (still minimized).
//! A match is detected by polling for the game client window (`game_window_probe`).

#[path = "in_game/game_window_probe.rs"]
mod game_window_probe;
#[path = "in_game/in_game_launcher_window.rs"]
mod in_game_launcher_window;

use crate::app_root::AppRoot;
use game_window_probe::{Placement, PxRect};
use gpui_kit::*;
use in_game_launcher_window::{LAUNCHER_W, LauncherView, ToggleApp};
use std::time::Duration;

const POLL: Duration = Duration::from_secs(2);
/// The app over the game (logical px), like MetaTFT's in-game window.
const OVERLAY_W: f32 = 1300.;
const OVERLAY_H: f32 = 700.;
/// Launcher distance from the game's top-right corner (logical px).
const LAUNCHER_RIGHT: f32 = 200.;
const LAUNCHER_TOP: f32 = 10.;

#[derive(Default)]
pub struct InGameMode {
    /// A match is running and the app stepped aside for it.
    active: bool,
    /// The game window (physical px).
    game: PxRect,
    /// Main window placement before the match.
    saved: Option<Placement>,
    /// The app is currently shown over the game.
    shown: bool,
    launcher: Option<AnyWindowHandle>,
    launcher_view: Option<Entity<LauncherView>>,
    /// Where the user left the launcher (kept for the next match).
    launcher_origin: Option<Point<Pixels>>,
    _launcher_events: Option<Subscription>,
}

impl InGameMode {
    pub fn active(&self) -> bool {
        self.active
    }
}

/// Polls for a match for as long as the root view lives. Dev screenshots
/// (`TFT_CAPTURE=1 TFT_OPEN_LAUNCHER=1`) only open the launcher off-screen.
pub fn watch(window: &mut Window, cx: &mut Context<AppRoot>) {
    if crate::offscreen_capture_mode::enabled() {
        if std::env::var("TFT_OPEN_LAUNCHER").is_ok_and(|v| v == "1") {
            cx.spawn_in(window, async |this, cx| {
                cx.background_executor().timer(Duration::from_secs(2)).await;
                this.update_in(cx, |root, window, cx| root.open_launcher(point(px(0.), px(0.)), window, cx)).ok();
            })
            .detach();
        }
        return;
    }
    cx.spawn_in(window, async |this, cx| {
        loop {
            cx.background_executor().timer(POLL).await;
            let game = cx.background_spawn(async { game_window_probe::game_rect() }).await;
            if this.update_in(cx, |root, window, cx| root.on_game_poll(game, window, cx)).is_err() {
                break;
            }
        }
    })
    .detach();
}

impl AppRoot {
    fn on_game_poll(&mut self, game: Option<PxRect>, window: &mut Window, cx: &mut Context<Self>) {
        match (self.in_game.active, game) {
            (false, Some(game)) => self.enter_game(game, window, cx),
            (true, Some(game)) => self.in_game.game = game,
            (true, None) => self.leave_game(window, cx),
            (false, None) => {}
        }
    }

    fn enter_game(&mut self, game: PxRect, window: &mut Window, cx: &mut Context<Self>) {
        let Some(raw) = game_window_probe::raw_handle(window) else { return };
        let Some(saved) = game_window_probe::save_placement(raw) else { return };
        // App on another monitor: it does not cover the game, leave it alone.
        if !saved.normal_rect().intersects(&game) {
            return;
        }
        self.in_game = InGameMode { game, saved: Some(saved), active: true, ..std::mem::take(&mut self.in_game) };
        window.minimize_window();
        let scale = window.scale_factor();
        let origin = self.in_game.launcher_origin.unwrap_or_else(|| {
            point(px(game.right as f32 / scale - LAUNCHER_RIGHT - LAUNCHER_W), px(game.top as f32 / scale + LAUNCHER_TOP))
        });
        self.open_launcher(origin, window, cx);
        if !crate::pinned_comps_state::pinned_ids(cx).is_empty() && !self.pinned_comps.window.read(cx).is_open() {
            self.toggle_pinned_window(cx);
        }
    }

    fn leave_game(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_launcher(cx);
        let saved = self.in_game.saved.take();
        self.in_game.active = false;
        self.in_game.shown = false;
        let (Some(saved), Some(raw)) = (saved, game_window_probe::raw_handle(window)) else { return };
        let topmost = self.pinned;
        // Posted: the native call resizes this window, which must not happen inside an update.
        cx.spawn_in(window, async move |_, _| game_window_probe::restore_placement_minimized(raw, saved, topmost)).detach();
    }

    /// Launcher logo / Alt+Q during a match: show the app centered over the game, or hide it.
    pub(crate) fn toggle_in_game_app(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.in_game.shown {
            self.in_game.shown = false;
            window.minimize_window();
            return;
        }
        let Some(raw) = game_window_probe::raw_handle(window) else { return };
        self.in_game.shown = true;
        let scale = window.scale_factor();
        let rect = self.in_game.game.centered((OVERLAY_W * scale) as i32, (OVERLAY_H * scale) as i32);
        cx.spawn_in(window, async move |_, cx| {
            game_window_probe::show_over_game(raw, rect);
            cx.update(|window, _| window.activate_window()).ok();
        })
        .detach();
    }

    fn open_launcher(&mut self, origin: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if self.in_game.launcher.is_some() {
            return;
        }
        if self.in_game.launcher_view.is_none() {
            let view = cx.new(|_| LauncherView);
            self.in_game._launcher_events = Some(cx.subscribe_in(&view, window, |root, _, _: &ToggleApp, window, cx| root.toggle_in_game_app(window, cx)));
            self.in_game.launcher_view = Some(view);
        }
        let Some(view) = self.in_game.launcher_view.clone() else { return };
        let opening = cx.open_window(in_game_launcher_window::window_options(origin), move |window, _| {
            in_game_launcher_window::prepare(window);
            view
        });
        cx.spawn(async move |this, cx| {
            let result = opening.await;
            this.update(cx, |root, cx| match result {
                // The match may have ended meanwhile.
                Ok(handle) if root.in_game.active || crate::offscreen_capture_mode::enabled() => root.in_game.launcher = Some(handle.into()),
                Ok(handle) => {
                    handle.update(cx, |_, window, _| window.remove_window()).ok();
                }
                Err(err) => eprintln!("Không mở được nút trong game: {err:#}"),
            })
            .ok();
        })
        .detach();
    }

    fn close_launcher(&mut self, cx: &mut Context<Self>) {
        let Some(handle) = self.in_game.launcher.take() else { return };
        let origin = handle
            .update(cx, |_, window, _| {
                let origin = window.bounds().origin;
                window.remove_window();
                origin
            })
            .ok();
        if origin.is_some() {
            self.in_game.launcher_origin = origin;
        }
    }
}
