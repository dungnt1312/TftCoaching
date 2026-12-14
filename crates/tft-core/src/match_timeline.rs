//! Round-by-round recording of one finished match, available only when the player had MetaTFT's
//! desktop app running: health, gold, level, rolls, both boards, bench, shops and damage of every
//! round. Found through `PlayerMatch::timeline_url`. Post-game data only, fetched when the user
//! opens the match and kept in the HTTP cache like the lobby (`match_detail`); augments and win
//! chances in the file are never read. Parsing lives in `match_timeline_parsing`.

use crate::player_profile::MatchUnit;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundOutcome {
    Win,
    Loss,
}

/// A champion on a board cell (1–7 = back row … 22–28 = front row) or bench slot.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedUnit {
    pub cell: u8,
    pub unit: MatchUnit,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShopSlot {
    pub unit: String,
    pub bought: bool,
}

/// What one champion did in one fight.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct UnitDamage {
    pub unit: String,
    pub physical: u32,
    pub magic: u32,
    pub true_damage: u32,
    pub total: u32,
    pub blocked: u32,
    /// Healing + shielding.
    pub healed: u32,
}

/// One player's health after a round (0 = out).
#[derive(Debug, Clone, PartialEq)]
pub struct Standing {
    /// "Name#TAG".
    pub riot_id: String,
    pub health: u32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct TimelineRound {
    /// "4-2".
    pub label: String,
    /// Against a player (else monsters).
    pub pvp: bool,
    /// `None` when the recording does not say (e.g. a draw).
    pub outcome: Option<RoundOutcome>,
    /// "Name#TAG"; empty on monster rounds.
    pub opponent: String,
    pub health_before: u32,
    pub health: u32,
    /// Gold left when the round ended; unknown in the player's last round.
    pub gold: Option<u32>,
    pub level: u8,
    pub rolls: u32,
    /// Time spent looking at other boards.
    pub scouting_ms: u32,
    pub board: Vec<PlacedUnit>,
    pub opponent_board: Vec<PlacedUnit>,
    pub bench: Vec<PlacedUnit>,
    /// (item id, copies) not on a champion.
    pub item_bench: Vec<(String, u32)>,
    /// Every shop seen, oldest first.
    pub shops: Vec<Vec<ShopSlot>>,
    /// Most damage first.
    pub damage: Vec<UnitDamage>,
    pub opponent_damage: Vec<UnitDamage>,
    pub standings: Vec<Standing>,
}

impl TimelineRound {
    /// "4-2" → 4; 0 when unreadable.
    pub fn stage(&self) -> u8 {
        self.label.split_once('-').and_then(|(s, _)| s.parse().ok()).unwrap_or(0)
    }

    pub fn health_lost(&self) -> u32 {
        self.health_before.saturating_sub(self.health)
    }

    /// Opponent's name without the tag.
    pub fn opponent_name(&self) -> &str {
        self.opponent.rsplit_once('#').map_or(self.opponent.as_str(), |(name, _)| name)
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MatchTimeline {
    /// "Name#TAG" of the recorded player.
    pub riot_id: String,
    /// Oldest first, never empty when parsed.
    pub rounds: Vec<TimelineRound>,
}
