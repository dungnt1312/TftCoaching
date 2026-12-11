//! In-game mode, like MetaTFT: while a TFT match runs on the monitor the app is on, the big app
//! window steps aside (minimized) and a small launcher (logo) sits in the game's top-right
//! corner. The logo or Alt+Q shows the app as a centered ~1300×700 window above the game and
//! hides it again (the launcher and that window both remember where they were dragged); the pinned comp window opens by itself when a comp is pinned. When the match
//! ends the launcher closes and the app gets its previous size back (still minimized).
//! A match is detected by polling for the game client window (`game_window_probe`).

#[path = "in_game/game_window_probe.rs"]
mod game_window_probe;
#[path = "in_game/in_game_launcher_window.rs"]
mod in_game_launcher_window;

use crate::app_root::AppRoot;
use game_window_probe::{Placement, PxRect};
use gpui_kit::*;
use in_game_launcher_window::{LAUNCHER_W, LauncherEvent, LauncherView};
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
        // Where the user last dragged it, else near the game's top-right corner.
        let origin = self.prefs.launcher_origin.map(|[x, y]| point(px(x), px(y))).unwrap_or_else(|| {
            point(px(game.right as f32 / scale - LAUNCHER_RIGHT - LAUNCHER_W), px(game.top as f32 / scale + LAUNCHER_TOP))
        });
        self.open_launcher(origin, window, cx);
        if !crate::pinned_comps_state::pinned_ids(cx).is_empty() && !self.pinned_comps.window.read(cx).is_open() {
            self.toggle_pinned_window(cx);
        }
    }

    fn leave_game(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_launcher(cx);
        if self.in_game.shown {
            self.remember_in_game_app_rect(window);
        }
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
            self.remember_in_game_app_rect(window);
            window.minimize_window();
            return;
        }
        let Some(raw) = game_window_probe::raw_handle(window) else { return };
        self.in_game.shown = true;
        let scale = window.scale_factor();
        // Where the user last moved / resized it over this game, else centered.
        let game = self.in_game.game;
        let rect = self
            .prefs
            .in_game_app_rect
            .map(|[left, top, right, bottom]| PxRect { left, top, right, bottom })
            .filter(|r| r.width() >= 400 && r.height() >= 300 && r.intersects(&game))
            .unwrap_or_else(|| game.centered((OVERLAY_W * scale) as i32, (OVERLAY_H * scale) as i32));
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
            let view = cx.new(|_| LauncherView::default());
            self.in_game._launcher_events = Some(cx.subscribe_in(&view, window, |root, _, event: &LauncherEvent, window, cx| match event {
                LauncherEvent::ToggleApp => root.toggle_in_game_app(window, cx),
                LauncherEvent::Moved => root.remember_launcher_origin(cx),
            }));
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
        if let Some(handle) = self.in_game.launcher.take() {
            handle.update(cx, |_, window, _| window.remove_window()).ok();
        }
    }

    /// Launcher dragged: open it there in the next matches too.
    fn remember_launcher_origin(&mut self, cx: &mut Context<Self>) {
        let Some(handle) = self.in_game.launcher else { return };
        if let Ok(origin) = handle.update(cx, |_, window, _| window.bounds().origin) {
            self.prefs.launcher_origin = Some([f32::from(origin.x), f32::from(origin.y)]);
            self.save_prefs();
        }
    }

    /// The app over the game is being hidden: keep where the user moved / resized it.
    fn remember_in_game_app_rect(&mut self, window: &Window) {
        let rect = game_window_probe::raw_handle(window).and_then(game_window_probe::window_rect);
        if let Some(r) = rect.filter(|r| r.width() >= 400 && r.height() >= 300) {
            self.prefs.in_game_app_rect = Some([r.left, r.top, r.right, r.bottom]);
            self.save_prefs();
        }
    }
}
