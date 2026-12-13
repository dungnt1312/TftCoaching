//! In-game mode, like MetaTFT: while a TFT match runs on the monitor the app is on, the big app
//! window steps aside (minimized) and a small launcher (logo) sits in the game's top-right
//! corner. The logo or Alt+Q shows the app as a centered ~1300×700 window above the game and
//! hides it again (the launcher and that window both remember where they were dragged); the
//! pinned comp window opens by itself when a comp is pinned and closes with the match. When the
//! match ends the launcher closes and the app gets its previous size back (still minimized
//! unless the user is looking at it). A match is detected by polling for the game client window
//! (`game_window_probe`); the decisions are pure functions in `in_game_rules`.

#[path = "in_game/game_window_probe.rs"]
mod game_window_probe;
#[path = "in_game/in_game_launcher_control.rs"]
mod in_game_launcher_control;
#[path = "in_game/in_game_launcher_window.rs"]
mod in_game_launcher_window;
#[path = "in_game/in_game_rules.rs"]
mod in_game_rules;
#[path = "in_game/tft_mode_gate.rs"]
mod tft_mode_gate;

use crate::app_root::AppRoot;
use game_window_probe::Placement;
use gpui_kit::*;
use in_game_launcher_window::LauncherView;
use in_game_rules::{GameProbe, PollAction, PxRect};
use std::time::Duration;
use tft_core::local_game_mode_probe::read_game_mode;
use tft_mode_gate::TftModeGate;

const POLL: Duration = Duration::from_secs(2);
/// The app over the game (logical px), like MetaTFT's in-game window.
const OVERLAY_W: f32 = 1300.;
const OVERLAY_H: f32 = 700.;

#[derive(Default)]
pub struct InGameMode {
    /// A match is running and the app stepped aside for it.
    active: bool,
    /// The game window (physical px).
    game: PxRect,
    /// Main window placement before the match.
    saved: Option<Placement>,
    /// The main window's normal bounds (logical px) before the match: what to remember if the
    /// app is closed during the match.
    saved_bounds: Option<Bounds<Pixels>>,
    /// The app was put over the game by us (it may have been minimized since).
    shown: bool,
    /// The pinned strip was opened by this mode (and closes with the match).
    strip_auto_opened: bool,
    /// The game rect the default launcher spot was computed for, and whether it was already
    /// moved once because that rect changed (loading size -> borderless fullscreen).
    launcher_placed_for: PxRect,
    launcher_repositioned: bool,
    launcher: Option<AnyWindowHandle>,
    launcher_opening: bool,
    launcher_view: Option<Entity<LauncherView>>,
    _launcher_events: Option<Subscription>,
}

impl InGameMode {
    pub fn active(&self) -> bool {
        self.active
    }

    /// The user toggled the strip himself: it is his now, the match end leaves it open.
    pub fn strip_toggled_by_user(&mut self) {
        self.strip_auto_opened = false;
    }
}

/// Polls for a match for as long as the root view lives. Dev screenshots
/// (`TFT_CAPTURE=1 TFT_OPEN_LAUNCHER=1`) only open the launcher off-screen.
pub fn watch(window: &mut Window, cx: &mut Context<AppRoot>) {
    if crate::offscreen_capture_mode::enabled() {
        if std::env::var("TFT_OPEN_LAUNCHER").is_ok_and(|v| v == "1") {
            cx.spawn_in(window, async |this, cx| {
                cx.background_executor().timer(Duration::from_secs(2)).await;
                this.update_in(cx, |root, window, cx| root.open_launcher(point(px(0.), px(0.)), None, window, cx)).ok();
            })
            .detach();
        }
        return;
    }
    cx.spawn_in(window, async |this, cx| {
        // Per-match "is it TFT" verdict (see `tft_mode_gate`); the local API request runs on the
        // background executor together with the window probe, never on the UI thread.
        let mut gate = TftModeGate::default();
        loop {
            cx.background_executor().timer(POLL).await;
            let asked = gate;
            let (probe, reading) = cx
                .background_spawn(async move {
                    let probe = game_window_probe::probe_game();
                    (probe, asked.wants_reading(probe).then(read_game_mode).flatten())
                })
                .await;
            gate.observe(probe, reading);
            let probe = gate.filter(probe);
            if this.update_in(cx, |root, window, cx| root.on_game_poll(probe, window, cx)).is_err() {
                break;
            }
        }
    })
    .detach();
}

impl AppRoot {
    fn on_game_poll(&mut self, probe: GameProbe, window: &mut Window, cx: &mut Context<Self>) {
        match in_game_rules::poll_action(self.in_game.active, probe) {
            PollAction::Enter(game) => self.enter_game(game, window, cx),
            PollAction::UpdateGame(game) => {
                self.in_game.game = game;
                self.reposition_launcher_for_new_game_rect(game, cx);
            }
            PollAction::Leave => self.leave_game(window, cx),
            PollAction::Nothing => {}
        }
    }

    fn enter_game(&mut self, game: PxRect, window: &mut Window, cx: &mut Context<Self>) {
        let Some(raw) = game_window_probe::raw_handle(window) else { return };
        let Some(saved) = game_window_probe::save_placement(raw) else { return };
        // App on another monitor: it does not cover the game, leave it alone. Screen space on both
        // sides (`GetWindowRect`); the placement rect is workspace space and only stands in for a
        // minimized window, whose real rect is the parked origin.
        let app_rect = if game_window_probe::is_iconic(raw) { None } else { game_window_probe::window_rect(raw) };
        if !in_game_rules::app_on_game_monitor(app_rect.unwrap_or_else(|| saved.normal_rect()), game) {
            return;
        }
        // Before minimizing: the launcher goes on the monitor the app (and so the game) is on.
        let (origin, display_id) = self.launcher_spot(game, window, cx);
        let saved_bounds = window.window_bounds().get_bounds();
        self.in_game = InGameMode {
            game,
            launcher_placed_for: game,
            launcher_repositioned: false,
            saved: Some(saved),
            saved_bounds: Some(saved_bounds),
            active: true,
            ..std::mem::take(&mut self.in_game)
        };
        window.minimize_window();
        self.open_launcher(origin, display_id, window, cx);
        if !crate::pinned_comps_state::pinned_ids(cx).is_empty() && !self.pinned_comps.window.read(cx).is_open() {
            self.toggle_pinned_window(cx);
            self.in_game.strip_auto_opened = true;
        }
    }

    fn leave_game(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_launcher(cx);
        if self.in_game.shown {
            self.remember_in_game_app_rect(window);
        }
        if std::mem::take(&mut self.in_game.strip_auto_opened) {
            self.close_pinned_window(cx);
        }
        let saved = self.in_game.saved.take();
        self.in_game.saved_bounds = None;
        self.in_game.active = false;
        self.in_game.shown = false;
        let (Some(saved), Some(raw)) = (saved, game_window_probe::raw_handle(window)) else { return };
        let topmost = self.pinned;
        // Posted: the native call resizes this window, which must not happen inside an update.
        cx.spawn_in(window, async move |_, _| game_window_probe::restore_placement(raw, saved, topmost)).detach();
    }

    /// Launcher logo / Alt+Q during a match: show the app centered over the game, or hide it.
    /// "Shown" follows the real window (the user may have minimized it with its caption button).
    pub(crate) fn toggle_in_game_app(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(raw) = game_window_probe::raw_handle(window) else { return };
        if self.in_game.shown && !game_window_probe::is_iconic(raw) {
            self.in_game.shown = false;
            self.remember_in_game_app_rect(window);
            window.minimize_window();
            // Posted (like every native window call here): the game gets its focus back.
            cx.spawn_in(window, async |_, _| game_window_probe::focus_game()).detach();
            return;
        }
        self.show_in_game_app(window, cx);
    }

    /// Shows the app over the game (also when it is already there: brings it forward).
    pub(crate) fn show_in_game_app(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(raw) = game_window_probe::raw_handle(window) else { return };
        self.in_game.shown = true;
        let scale = window.scale_factor();
        // Where the user last moved / resized it over this game, else centered.
        let game = self.in_game.game;
        let rect = in_game_rules::usable_app_rect(self.prefs.in_game_app_rect, game)
            .unwrap_or_else(|| game.centered((OVERLAY_W * scale) as i32, (OVERLAY_H * scale) as i32));
        // Posted: the native call resizes this window, which must not happen inside an update.
        cx.spawn_in(window, async move |_, _| game_window_probe::show_over_game(raw, rect)).detach();
    }

    /// The main window's rect to remember on close (logical px: x, y, w, h), or `None` when
    /// there is nothing trustworthy: during a match the pre-match bounds, never the overlay rect
    /// or the parked origin of a minimized window.
    pub(crate) fn window_rect_for_prefs(&self, window: &Window) -> Option<[f32; 4]> {
        let b = self.in_game.saved_bounds.unwrap_or_else(|| window.window_bounds().get_bounds());
        let rect = [f32::from(b.origin.x), f32::from(b.origin.y), f32::from(b.size.width), f32::from(b.size.height)];
        in_game_rules::sane_window_rect(rect[0], rect[1], rect[2], rect[3]).then_some(rect)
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
