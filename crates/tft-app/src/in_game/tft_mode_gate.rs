//! Pure rule that keeps the in-game mode TFT-only. The game window class (`RiotWindowClass`) is
//! shared by every League mode, so the game's own mode is asked (`tft_core::local_game_mode_probe`).
//!
//! Trade-off: a confirmed TFT match enters, a confirmed other mode (Summoner's Rift, ARAM, ...)
//! never enters and is not asked again until the game window is gone. While the game client does
//! not answer yet (loading screen) the gate keeps asking for `MAX_UNKNOWN_POLLS` polls and then
//! fails OPEN (enters, as before this gate existed): a TFT player whose API is blocked or slow
//! loses nothing but a delay, at the price of a long-loading non-TFT match entering by mistake.

use super::in_game_rules::GameProbe;
use tft_core::local_game_mode_probe::GameModeReading;

/// Polls (2 s each) without any answer after which the match is treated as TFT (~60 s).
pub const MAX_UNKNOWN_POLLS: u32 = 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    /// No answer yet; counts the polls spent asking.
    Pending(u32),
    Tft,
    NotTft,
}

impl Default for Verdict {
    fn default() -> Self {
        Verdict::Pending(0)
    }
}

/// Per-match verdict cache. Lives as long as the poll loop; `observe` resets it when the game
/// window disappears.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TftModeGate {
    verdict: Verdict,
}

impl TftModeGate {
    /// Whether this poll should ask the game for its mode: a game window exists and the verdict
    /// is not final yet.
    pub fn wants_reading(&self, probe: GameProbe) -> bool {
        probe != GameProbe::Gone && matches!(self.verdict, Verdict::Pending(_))
    }

    /// Feeds one poll: the window probe and the reading (`None` when not asked or unanswered).
    pub fn observe(&mut self, probe: GameProbe, reading: Option<GameModeReading>) {
        if probe == GameProbe::Gone {
            *self = Self::default();
            return;
        }
        if let Verdict::Pending(polls) = self.verdict {
            self.verdict = match reading {
                Some(GameModeReading::Tft) => Verdict::Tft,
                Some(GameModeReading::Other) => Verdict::NotTft,
                None if polls + 1 >= MAX_UNKNOWN_POLLS => Verdict::Tft,
                None => Verdict::Pending(polls + 1),
            };
        }
    }

    /// The probe the entry rule may see: a visible game that is not (yet) confirmed as TFT looks
    /// like a window with no usable rect, so it can neither enter nor end a running match.
    pub fn filter(&self, probe: GameProbe) -> GameProbe {
        match (probe, self.verdict) {
            (GameProbe::Running(_), Verdict::Pending(_) | Verdict::NotTft) => GameProbe::Hold,
            _ => probe,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::in_game_mode::in_game_rules::{PollAction, PxRect, poll_action};

    const SCREEN: PxRect = PxRect { left: 0, top: 0, right: 1920, bottom: 1080 };
    const RUNNING: GameProbe = GameProbe::Running(SCREEN);

    fn poll(gate: &mut TftModeGate, active: bool, probe: GameProbe, reading: Option<GameModeReading>) -> PollAction {
        gate.observe(probe, reading);
        poll_action(active, gate.filter(probe))
    }

    #[test]
    fn confirmed_tft_enters() {
        let mut gate = TftModeGate::default();
        assert!(gate.wants_reading(RUNNING));
        assert_eq!(poll(&mut gate, false, RUNNING, Some(GameModeReading::Tft)), PollAction::Enter(SCREEN));
        assert!(!gate.wants_reading(RUNNING), "verdict is cached");
    }

    #[test]
    fn confirmed_other_mode_never_enters_and_is_not_asked_again() {
        let mut gate = TftModeGate::default();
        assert_eq!(poll(&mut gate, false, RUNNING, Some(GameModeReading::Other)), PollAction::Nothing);
        assert!(!gate.wants_reading(RUNNING));
        for _ in 0..100 {
            assert_eq!(poll(&mut gate, false, RUNNING, None), PollAction::Nothing);
        }
    }

    #[test]
    fn unknown_keeps_asking_then_fails_open() {
        let mut gate = TftModeGate::default();
        for _ in 0..MAX_UNKNOWN_POLLS - 1 {
            assert!(gate.wants_reading(RUNNING));
            assert_eq!(poll(&mut gate, false, RUNNING, None), PollAction::Nothing);
        }
        assert_eq!(poll(&mut gate, false, RUNNING, None), PollAction::Enter(SCREEN));
        assert!(!gate.wants_reading(RUNNING));
    }

    #[test]
    fn late_answer_still_wins_over_the_timeout() {
        let mut gate = TftModeGate::default();
        for _ in 0..MAX_UNKNOWN_POLLS - 2 {
            gate.observe(RUNNING, None);
        }
        assert_eq!(poll(&mut gate, false, RUNNING, Some(GameModeReading::Other)), PollAction::Nothing);
        assert!(!gate.wants_reading(RUNNING));
    }

    #[test]
    fn game_window_gone_resets_for_the_next_match() {
        let mut gate = TftModeGate::default();
        gate.observe(RUNNING, Some(GameModeReading::Other));
        assert_eq!(poll(&mut gate, false, GameProbe::Gone, None), PollAction::Nothing);
        assert!(gate.wants_reading(RUNNING));
        assert_eq!(poll(&mut gate, false, RUNNING, Some(GameModeReading::Tft)), PollAction::Enter(SCREEN));
    }

    #[test]
    fn running_match_follows_updates_and_leaves_on_gone() {
        let mut gate = TftModeGate::default();
        gate.observe(RUNNING, Some(GameModeReading::Tft));
        assert_eq!(poll(&mut gate, true, RUNNING, None), PollAction::UpdateGame(SCREEN));
        assert_eq!(poll(&mut gate, true, GameProbe::Gone, None), PollAction::Leave);
    }

    #[test]
    fn no_game_window_is_never_asked() {
        assert!(!TftModeGate::default().wants_reading(GameProbe::Gone));
        assert!(TftModeGate::default().wants_reading(GameProbe::Hold));
    }
}
