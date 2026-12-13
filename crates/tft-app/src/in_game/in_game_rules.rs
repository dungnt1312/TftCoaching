//! Pure decisions of the in-game mode (no Win32 / GPUI calls) so they can be unit tested:
//! what a poll of the game window means, whether the app sits on the game's monitor, where the
//! launcher goes, how the main window is put back after a match and which window rect is worth
//! persisting.

/// A rectangle in physical screen pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PxRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl PxRect {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }

    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }

    pub fn intersects(&self, other: &PxRect) -> bool {
        self.left < other.right && other.left < self.right && self.top < other.bottom && other.top < self.bottom
    }

    pub fn center(&self) -> (i32, i32) {
        (self.left + self.width() / 2, self.top + self.height() / 2)
    }

    pub fn contains_point(&self, (x, y): (i32, i32)) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }

    /// A `w`×`h` rectangle centered in `self`, shrunk to at most 90 % of it.
    pub fn centered(&self, w: i32, h: i32) -> PxRect {
        let w = w.min(self.width() * 9 / 10).max(1);
        let h = h.min(self.height() * 9 / 10).max(1);
        let left = self.left + (self.width() - w) / 2;
        let top = self.top + (self.height() - h) / 2;
        PxRect { left, top, right: left + w, bottom: top + h }
    }
}

/// What one look at the game client's window found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameProbe {
    /// No game window: no match.
    Gone,
    /// The window exists but says nothing about its place (minimized by alt-tab out of an
    /// exclusive fullscreen, a tiny loading window, a failed rect query): the match goes on.
    Hold,
    /// The game window, visible, at this rect.
    Running(PxRect),
}

/// What the poll result means for the mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PollAction {
    Nothing,
    Enter(PxRect),
    UpdateGame(PxRect),
    Leave,
}

/// Smallest game window (px) that counts as a running match.
const MIN_GAME_SIDE: i32 = 200;

/// A visible game rect, or `Hold` when it is too small to be the match.
pub fn classify_game_rect(rect: PxRect) -> GameProbe {
    if rect.width() >= MIN_GAME_SIDE && rect.height() >= MIN_GAME_SIDE { GameProbe::Running(rect) } else { GameProbe::Hold }
}

/// The match state machine: only a missing window ends a match; a minimized one does not.
pub fn poll_action(active: bool, probe: GameProbe) -> PollAction {
    match (active, probe) {
        (false, GameProbe::Running(game)) => PollAction::Enter(game),
        (true, GameProbe::Running(game)) => PollAction::UpdateGame(game),
        (true, GameProbe::Gone) => PollAction::Leave,
        _ => PollAction::Nothing,
    }
}

/// The app is "on the game's monitor" when its window's centre lies inside the game window (a
/// 1 px overlap of the invisible resize borders on a neighbouring monitor does not count).
pub fn app_on_game_monitor(app_rect: PxRect, game: PxRect) -> bool {
    game.contains_point(app_rect.center())
}

/// Launcher distance from the game's top-right corner (logical px).
const LAUNCHER_RIGHT: f32 = 200.;
const LAUNCHER_TOP: f32 = 10.;

/// Default launcher origin (logical px) near the game's top-right corner; `scale` is the DPI
/// scale of the monitor the game is on.
pub fn default_launcher_origin(game: PxRect, scale: f32, launcher_w: f32) -> (f32, f32) {
    (game.right as f32 / scale - LAUNCHER_RIGHT - launcher_w, game.top as f32 / scale + LAUNCHER_TOP)
}

/// The default launcher spot was computed for `placed_for`; the game window has since changed to
/// `now` (loading size -> borderless fullscreen). Move it once, and only when the user has no
/// saved launcher spot of his own (a saved or dragged one is never overridden).
pub fn should_reposition_launcher(placed_for: PxRect, now: PxRect, has_saved_origin: bool, already_moved: bool) -> bool {
    !has_saved_origin && !already_moved && placed_for != now
}

/// The remembered rect of the app over the game, if it is still usable for this game window.
pub fn usable_app_rect(saved: Option<[i32; 4]>, game: PxRect) -> Option<PxRect> {
    saved
        .map(|[left, top, right, bottom]| PxRect { left, top, right, bottom })
        .filter(|r| r.width() >= 400 && r.height() >= 300 && r.intersects(&game))
}

// `WINDOWPLACEMENT.showCmd` values (`SW_*`), kept here so the decision is testable.
pub const SHOW_NORMAL: u32 = 1;
pub const SHOW_MINIMIZED: u32 = 2;
pub const SHOW_MINIMIZE: u32 = 6;
pub const SHOW_MIN_NO_ACTIVE: u32 = 7;

fn is_minimized_cmd(cmd: u32) -> bool {
    matches!(cmd, SHOW_MINIMIZED | SHOW_MINIMIZE | SHOW_MIN_NO_ACTIVE)
}

/// `showCmd` for putting the main window back at the end of the match: still minimized when it
/// is minimized now; when the user is looking at it, it stays visible (with its pre-match show
/// state, or normal when it was minimized before the match).
pub fn leave_show_cmd(iconic_now: bool, saved_show_cmd: u32) -> u32 {
    if iconic_now {
        SHOW_MIN_NO_ACTIVE
    } else if is_minimized_cmd(saved_show_cmd) {
        SHOW_NORMAL
    } else {
        saved_show_cmd
    }
}

/// A window rect (logical px: x, y, w, h) worth remembering for the next start: finite, a real
/// size and not the parked origin (about -32000) of a minimized window.
pub fn sane_window_rect(x: f32, y: f32, w: f32, h: f32) -> bool {
    const LIMIT: f32 = 20_000.;
    [x, y, w, h].iter().all(|v| v.is_finite()) && x.abs() < LIMIT && y.abs() < LIMIT && w >= 760. && h >= 520.
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: PxRect = PxRect { left: 0, top: 0, right: 1920, bottom: 1080 };

    #[test]
    fn centered_keeps_size_and_centers() {
        assert_eq!(SCREEN.centered(1300, 700), PxRect { left: 310, top: 190, right: 1610, bottom: 890 });
    }

    #[test]
    fn centered_shrinks_to_ninety_percent() {
        let small = PxRect { left: 100, top: 0, right: 1100, bottom: 600 };
        let r = small.centered(1300, 700);
        assert_eq!((r.width(), r.height()), (900, 540));
        assert_eq!((r.left, r.top), (150, 30));
    }

    #[test]
    fn intersects_only_when_overlapping() {
        let second = PxRect { left: 1920, top: 0, right: 3840, bottom: 1080 };
        assert!(!SCREEN.intersects(&second));
        assert!(SCREEN.intersects(&PxRect { left: 1800, top: 10, right: 2000, bottom: 50 }));
    }

    #[test]
    fn poll_enters_updates_and_leaves() {
        assert_eq!(poll_action(false, GameProbe::Running(SCREEN)), PollAction::Enter(SCREEN));
        assert_eq!(poll_action(true, GameProbe::Running(SCREEN)), PollAction::UpdateGame(SCREEN));
        assert_eq!(poll_action(true, GameProbe::Gone), PollAction::Leave);
        assert_eq!(poll_action(false, GameProbe::Gone), PollAction::Nothing);
    }

    #[test]
    fn minimized_game_is_still_a_match() {
        assert_eq!(poll_action(true, GameProbe::Hold), PollAction::Nothing);
        assert_eq!(poll_action(false, GameProbe::Hold), PollAction::Nothing);
    }

    #[test]
    fn tiny_game_window_is_held_not_entered() {
        let iconic = PxRect { left: -32000, top: -32000, right: -31840, bottom: -31972 };
        assert_eq!(classify_game_rect(iconic), GameProbe::Hold);
        assert_eq!(classify_game_rect(SCREEN), GameProbe::Running(SCREEN));
    }

    #[test]
    fn monitor_test_uses_the_app_centre() {
        let game = SCREEN;
        // Parked on the neighbouring monitor with its resize border spilling 8 px over.
        let spill = PxRect { left: 1912, top: 100, right: 3000, bottom: 900 };
        assert!(spill.intersects(&game));
        assert!(!app_on_game_monitor(spill, game));
        assert!(app_on_game_monitor(PxRect { left: 300, top: 100, right: 1500, bottom: 900 }, game));
    }

    #[test]
    fn launcher_default_uses_given_scale() {
        let game = PxRect { left: 2560, top: 0, right: 5120, bottom: 1440 };
        let (x, y) = default_launcher_origin(game, 1.25, 58.);
        assert_eq!((x, y), (5120. / 1.25 - 200. - 58., 10.));
    }

    #[test]
    fn launcher_moves_once_for_a_changed_game_rect_without_saved_spot() {
        let loading = PxRect { left: 100, top: 100, right: 1380, bottom: 820 };
        assert!(should_reposition_launcher(loading, SCREEN, false, false));
        assert!(!should_reposition_launcher(SCREEN, SCREEN, false, false), "same rect");
        assert!(!should_reposition_launcher(loading, SCREEN, true, false), "user's own spot");
        assert!(!should_reposition_launcher(loading, SCREEN, false, true), "only once");
    }

    #[test]
    fn saved_app_rect_must_overlap_game_and_be_big() {
        let ok = [300, 100, 1500, 900];
        assert!(usable_app_rect(Some(ok), SCREEN).is_some());
        assert!(usable_app_rect(Some([2000, 0, 3300, 800]), SCREEN).is_none());
        assert!(usable_app_rect(Some([0, 0, 300, 200]), SCREEN).is_none());
        assert!(usable_app_rect(None, SCREEN).is_none());
    }

    #[test]
    fn leave_keeps_minimized_or_visible_state() {
        assert_eq!(leave_show_cmd(true, SHOW_NORMAL), SHOW_MIN_NO_ACTIVE);
        assert_eq!(leave_show_cmd(false, SHOW_NORMAL), SHOW_NORMAL);
        assert_eq!(leave_show_cmd(false, 3), 3);
        // Minimized before the match but the user opened it since: visible, not minimized again.
        assert_eq!(leave_show_cmd(false, SHOW_MINIMIZED), SHOW_NORMAL);
        assert_eq!(leave_show_cmd(false, SHOW_MIN_NO_ACTIVE), SHOW_NORMAL);
    }

    #[test]
    fn minimized_origin_is_never_persisted() {
        assert!(sane_window_rect(100., 80., 1180., 820.));
        assert!(sane_window_rect(-1900., 20., 1180., 820.));
        assert!(!sane_window_rect(-32000., -32000., 1180., 820.));
        assert!(!sane_window_rect(0., 0., 160., 28.));
        assert!(!sane_window_rect(f32::NAN, 0., 1180., 820.));
    }
}
