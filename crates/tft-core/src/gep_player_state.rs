//! The local player's own board, read from Overwolf GEP (TFT, game id 28164) info updates that the
//! Overwolf bridge forwards as `{"info": {<category>: {<key>: <value>}}}`.
//!
//! Riot / Overwolf rules: only the local player's own data is kept. Opponent boards
//! (`opponent_board_pieces`), other players' item benches, the roster and augment data are
//! ignored on purpose and never stored.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct OwnedUnit {
    /// Asset name, e.g. `DA_Thresh19`.
    pub name: String,
    pub star: u8,
    pub items: Vec<String>,
}

/// What the suggester needs from the match.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerState {
    /// Board + bench.
    pub units: Vec<OwnedUnit>,
    /// Loose items on the local player's item bench (components and completed items).
    pub bench_items: Vec<String>,
    pub level: Option<u8>,
    /// "3-2".
    pub stage: Option<String>,
}

impl PlayerState {
    pub fn is_empty(&self) -> bool {
        self.units.is_empty() && self.bench_items.is_empty()
    }

    /// Stage number (the "3" of "3-2"); `None` before the first round update.
    pub fn stage_major(&self) -> Option<u8> {
        self.stage.as_deref()?.split('-').next()?.trim().parse().ok()
    }
}

/// At most this many own-name aliases are remembered (display name, game name, ...).
const MAX_NAMES: usize = 4;

/// Folds GEP info updates into the current `PlayerState`. Only the local player's own data is
/// kept: other players' item benches are never stored (an `item_bench` update is filtered on
/// arrival, or ignored while we don't know our own name yet), and board updates are ignored while
/// the player is spectating someone else's board.
#[derive(Debug, Default)]
pub struct GepStateAccumulator {
    local_names: Vec<String>,
    local_tag: Option<String>,
    board: Vec<OwnedUnit>,
    bench: Vec<OwnedUnit>,
    bench_items: Vec<String>,
    /// Watching another player's board (`board_spectate` names someone else).
    spectating_other: bool,
    level: Option<u8>,
    stage: Option<String>,
}

/// GEP values are usually JSON encoded as strings; accept both forms.
fn decode(value: &Value) -> Value {
    match value {
        Value::String(s) => serde_json::from_str(s).unwrap_or_else(|_| value.clone()),
        other => other.clone(),
    }
}

/// `{"cell_1": {"name": "DA_X", "level": "2", "item_1": "DA_Y", ...}, ...}` → units.
fn parse_pieces(value: &Value) -> Vec<OwnedUnit> {
    let Value::Object(cells) = decode(value) else { return Vec::new() };
    let mut units: Vec<(String, OwnedUnit)> = cells
        .into_iter()
        .filter_map(|(cell, piece)| {
            let name = piece.get("name")?.as_str()?.to_string();
            if name.is_empty() {
                return None;
            }
            let star = match piece.get("level") {
                Some(Value::String(s)) => s.parse().unwrap_or(1),
                Some(Value::Number(n)) => n.as_u64().unwrap_or(1) as u8,
                _ => 1,
            };
            let items = ["item_1", "item_2", "item_3"]
                .iter()
                .filter_map(|k| piece.get(*k)?.as_str().filter(|s| !s.is_empty()).map(String::from))
                .collect();
            Some((cell, OwnedUnit { name, star: star.clamp(1, 4), items }))
        })
        .collect();
    units.sort_by(|a, b| a.0.cmp(&b.0));
    units.into_iter().map(|(_, u)| u).collect()
}

impl GepStateAccumulator {
    /// Applies one forwarded message; returns true when the player state may have changed.
    pub fn apply(&mut self, message: &Value) -> bool {
        let mut changed = false;
        if let Some(Value::Array(events)) = message.get("events") {
            if events.iter().any(|e| e.get("name").and_then(Value::as_str) == Some("match_start")) {
                self.reset();
                changed = true;
            }
        }
        let Some(Value::Object(categories)) = message.get("info") else { return changed };
        for (category, keys) in categories {
            let Value::Object(keys) = keys else { continue };
            for (key, value) in keys {
                changed |= self.apply_key(category, key, value);
            }
        }
        changed
    }

    fn apply_key(&mut self, category: &str, key: &str, value: &Value) -> bool {
        match (category, key) {
            ("board", "board_pieces") if !self.spectating_other => self.board = parse_pieces(value),
            ("bench", "bench_pieces") if !self.spectating_other => self.bench = parse_pieces(value),
            ("bench", "item_bench") => {
                // Filtered right away; without our own name the update is dropped (it repeats often).
                if self.local_names.is_empty() {
                    return false;
                }
                self.bench_items = self.own_bench_items(&decode(value));
            }
            ("match_info", "board_spectate") => {
                let watched = value.as_str().unwrap_or_default().trim();
                let watched_name = watched.split('#').next().unwrap_or_default();
                self.spectating_other = !watched.is_empty() && !self.is_own_name(watched_name);
            }
            ("me", "summoner_name") => self.remember_name(value.as_str()),
            ("summoner_info", "display_name") => self.remember_name(value.as_str()),
            ("summoner_info", "player_info") => {
                let info = decode(value);
                for field in ["gameName", "displayName"] {
                    self.remember_name(info.get(field).and_then(Value::as_str));
                }
                if let Some(tag) = info.get("tagLine").and_then(Value::as_str).filter(|t| !t.is_empty()) {
                    self.local_tag = Some(tag.to_string());
                }
            }
            ("me", "xp") => self.level = decode(value).get("level").and_then(Value::as_u64).map(|l| l as u8),
            ("match_info", "round_type") => self.stage = decode(value).get("stage").and_then(Value::as_str).map(String::from),
            ("match_info", "match_state") => {
                // `in_progress: true` is only sent when a match starts: drop the previous match.
                if decode(value).get("in_progress").and_then(Value::as_bool) == Some(true) {
                    self.reset();
                }
            }
            // Everything else (opponent boards, roster, augments, shop, carousel, ...) is ignored.
            _ => return false,
        }
        true
    }

    fn is_own_name(&self, name: &str) -> bool {
        self.local_names.iter().any(|n| n.eq_ignore_ascii_case(name.trim()))
    }

    fn remember_name(&mut self, name: Option<&str>) {
        if let Some(name) = name.map(str::trim).filter(|n| !n.is_empty()) {
            if !self.is_own_name(name) && self.local_names.len() < MAX_NAMES {
                self.local_names.push(name.to_string());
            }
        }
    }

    /// The local player's loose items from an all-players `item_bench` list: name must match and,
    /// when both sides know it, the tag line too (game names alone are not unique).
    fn own_bench_items(&self, players: &Value) -> Vec<String> {
        let Value::Array(players) = players else { return Vec::new() };
        let mine = players.iter().find(|p| {
            let name_ok = p.get("summoner").and_then(Value::as_str).is_some_and(|s| self.is_own_name(s));
            let tag_ok = match (p.get("tag_line").and_then(Value::as_str), &self.local_tag) {
                (Some(theirs), Some(ours)) => theirs.eq_ignore_ascii_case(ours),
                _ => true,
            };
            name_ok && tag_ok
        });
        let Some(Value::Array(items)) = mine.and_then(|p| p.get("bench_items")) else { return Vec::new() };
        items
            .iter()
            .filter_map(|i| Some((i.get("name")?.as_str()?.to_string(), i.get("count").and_then(Value::as_u64).unwrap_or(1))))
            .filter(|(name, _)| !name.contains("Consumable") && !name.contains("Reforger"))
            .flat_map(|(name, count)| std::iter::repeat_n(name, count.min(9) as usize))
            .collect()
    }

    pub fn state(&self) -> PlayerState {
        PlayerState {
            units: self.board.iter().chain(self.bench.iter()).cloned().collect(),
            bench_items: self.bench_items.clone(),
            level: self.level,
            stage: self.stage.clone(),
        }
    }

    /// New match: forget the board, keep who we are.
    pub fn reset(&mut self) {
        let (names, tag) = (std::mem::take(&mut self.local_names), self.local_tag.take());
        *self = Self { local_names: names, local_tag: tag, ..Default::default() };
    }
}
