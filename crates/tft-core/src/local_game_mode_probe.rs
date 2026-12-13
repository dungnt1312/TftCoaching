//! Which game mode is the running League game client in? Read-only request to the game's own
//! Live Client Data API on loopback (`https://127.0.0.1:2999/liveclientdata/gamestats`, field
//! `gameMode`: "TFT" in Teamfight Tactics, "CLASSIC" / "ARAM" / ... elsewhere). Nothing is
//! injected into or read from the game process. The API serves a self-signed certificate, so
//! certificate checks are off for this one loopback client (it never talks to anything else).

use serde::Deserialize;
use std::time::Duration;

const GAME_STATS_URL: &str = "https://127.0.0.1:2999/liveclientdata/gamestats";
/// Short: the poll runs every 2 s and a closed port answers instantly anyway.
const TIMEOUT: Duration = Duration::from_millis(1200);

/// What the Live Client Data API said about the match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameModeReading {
    Tft,
    /// Any other mode (Summoner's Rift, ARAM, ...).
    Other,
}

#[derive(Deserialize)]
struct GameStats {
    #[serde(rename = "gameMode")]
    game_mode: String,
}

/// Classifies a `gamestats` body; `None` when it is not the expected JSON (no answer yet).
pub fn classify_game_stats(body: &str) -> Option<GameModeReading> {
    let stats: GameStats = serde_json::from_str(body).ok()?;
    let mode = stats.game_mode.trim();
    if mode.is_empty() {
        return None;
    }
    Some(if mode.eq_ignore_ascii_case("TFT") { GameModeReading::Tft } else { GameModeReading::Other })
}

/// Asks the local game client for its mode. `None` = no usable answer (API not up yet, e.g. on
/// the loading screen, or blocked): the caller decides what unknown means. Blocking: call it
/// from a background thread.
pub fn read_game_mode() -> Option<GameModeReading> {
    let client = reqwest::blocking::Client::builder()
        .timeout(TIMEOUT)
        .connect_timeout(TIMEOUT)
        .no_proxy()
        // Loopback only: the game's self-signed certificate cannot be verified.
        .danger_accept_invalid_certs(true)
        .build()
        .ok()?;
    let response = client.get(GAME_STATS_URL).send().ok()?.error_for_status().ok()?;
    classify_game_stats(&response.text().ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tft_and_other_modes_are_told_apart() {
        let tft = r#"{"gameMode":"TFT","gameTime":12.5,"mapName":"Map22","mapNumber":22,"mapTerrain":"Default"}"#;
        assert_eq!(classify_game_stats(tft), Some(GameModeReading::Tft));
        assert_eq!(classify_game_stats(r#"{"gameMode":"CLASSIC"}"#), Some(GameModeReading::Other));
        assert_eq!(classify_game_stats(r#"{"gameMode":"ARAM"}"#), Some(GameModeReading::Other));
    }

    #[test]
    fn garbage_or_empty_mode_is_unknown() {
        assert_eq!(classify_game_stats(""), None);
        assert_eq!(classify_game_stats("<html>"), None);
        assert_eq!(classify_game_stats(r#"{"errorCode":"x"}"#), None);
        assert_eq!(classify_game_stats(r#"{"gameMode":" "}"#), None);
    }
}
