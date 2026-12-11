//! Coaching numbers from the player's OWN recent matches (MetaTFT profile) measured against the
//! current meta snapshot: which meta comp each board was, level / board / item habits, LP trend.
//! Pure and deterministic — same input, same report, so the AI answer cache keys stay stable
//! (`player_coaching_tips` turns it into advice; the AI chat's `get_player_history` tool sends it
//! to the model). Augments are never looked at (Riot policy).

use crate::meta_snapshot::{CompTier, MetaSnapshot};
use crate::player_coaching_habit_stats::{board_stats, item_stats, level_stats, mean};
use crate::player_profile::{LpPoint, PlayerMatch, PlayerProfile, PlayerSummary, summarize};
use serde::Serialize;
use std::collections::BTreeMap;

/// A board counts as a meta comp when it has at least this share of the comp's units.
const COMP_MATCH_MIN_OVERLAP: f64 = 0.5;
/// Riot queue ids coached: normal (1090) and ranked (1100) — stable across sets. Hyper Roll,
/// Double Up and event modes play differently; 0 = unknown queue, kept.
const COACHED_QUEUES: [u32; 3] = [0, 1090, 1100];
const RANKED_QUEUE: u32 = 1100;

#[derive(Debug, Clone, Default, Serialize)]
pub struct CoachingReport {
    pub summary: SummaryStats,
    /// Count per placement 1..=8.
    pub placements: [u32; 8],
    /// Oldest → newest LP snapshot of this set, when MetaTFT has them.
    pub lp_first: Option<LpPoint>,
    pub lp_last: Option<LpPoint>,
    /// Played comps, most played first; boards matching no meta comp are grouped as `comp_id: None`.
    pub comps: Vec<CompPlay>,
    pub level: LevelStats,
    pub board: BoardStats,
    pub items: ItemStats,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct SummaryStats {
    pub games: usize,
    pub avg_place: f64,
    /// 0..=100
    pub top4_rate: f64,
    pub win_rate: f64,
}

impl From<PlayerSummary> for SummaryStats {
    fn from(s: PlayerSummary) -> Self {
        Self { games: s.games, avg_place: s.avg_place, top4_rate: s.top4_rate, win_rate: s.win_rate }
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct CompPlay {
    /// `MetaComp::id`, `None` = off-meta / unrecognized boards.
    pub comp_id: Option<String>,
    pub title: String,
    pub games: u32,
    pub avg_place: f64,
    pub top4: u32,
    /// The comp's meta average placement and tier in the current snapshot.
    pub meta_avg_place: Option<f64>,
    pub meta_tier: Option<CompTier>,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct LevelStats {
    /// Average final level in top-4 / bottom-4 games (0 when there were none).
    pub avg_top4: f64,
    pub avg_bot4: f64,
    /// Bottom-4 games that ended at level 7 or lower.
    pub bot4_at_7_or_lower: u32,
    pub avg_last_round_top4: f64,
    pub avg_last_round_bot4: f64,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct BoardStats {
    /// Games whose final board had fewer units than the player's level.
    pub games_with_empty_slots: u32,
    /// Average 2★-or-better share of the final board, 0..=1.
    pub avg_upgraded_share: f64,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ItemStats {
    /// Games that ended with unbuilt components sitting on units.
    pub games_with_loose_components: u32,
    /// Units holding 3 completed items.
    pub carry_builds: u32,
    /// Of those, builds sharing ≥ 2 items with the champion's most played items.
    pub carry_builds_meta: u32,
    /// Up to 3 off-meta carry builds: (unit id, its items, the champion's most played items).
    pub off_meta_examples: Vec<(String, Vec<String>, Vec<String>)>,
}

/// Meta comp index a final board belongs to (largest share of the comp's units on the board).
pub fn match_meta_comp(snapshot: &MetaSnapshot, m: &PlayerMatch) -> Option<usize> {
    let board: Vec<&str> = m.units.iter().map(|u| u.id.as_str()).collect();
    snapshot
        .comps
        .iter()
        .enumerate()
        .filter(|(_, c)| !c.units.is_empty())
        .map(|(i, c)| (i, c.units.iter().filter(|u| board.contains(&u.as_str())).count() as f64 / c.units.len() as f64))
        .filter(|(_, share)| *share >= COMP_MATCH_MIN_OVERLAP)
        .max_by(|a, b| a.1.total_cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
        .map(|(i, _)| i)
}


/// Builds the report over the latest matches `summarize` would use, keeping only normal / ranked
/// games with a known placement.
pub fn analyze(profile: &PlayerProfile, snapshot: &MetaSnapshot) -> CoachingReport {
    let matches: Vec<PlayerMatch> = profile
        .matches
        .iter()
        .filter(|m| (1..=8).contains(&m.placement) && COACHED_QUEUES.contains(&m.queue_id))
        .take(crate::player_profile::SUMMARY_GAMES)
        .cloned()
        .collect();
    let ranked_games = matches.iter().filter(|m| m.queue_id == RANKED_QUEUE).count() as u32;
    let (lp_first, lp_last) = lp_window(&profile.lp_history, ranked_games);
    let mut report = CoachingReport { summary: summarize(&matches).into(), lp_first, lp_last, ..Default::default() };
    for m in &matches {
        report.placements[m.placement as usize - 1] += 1;
    }
    report.comps = comp_plays(snapshot, &matches);
    report.level = level_stats(&matches);
    report.board = board_stats(&matches);
    report.items = item_stats(snapshot, &matches);
    report
}

/// LP at the start and end of the analysed ranked games: the newest snapshot, and the oldest one
/// taken no more than `ranked_games` games earlier (so the trend matches the games shown).
fn lp_window(history: &[LpPoint], ranked_games: u32) -> (Option<LpPoint>, Option<LpPoint>) {
    let Some(last) = history.last() else { return (None, None) };
    let start = last.games.saturating_sub(ranked_games);
    let first = history.iter().find(|p| p.games >= start).filter(|p| p.games < last.games);
    (first.cloned(), Some(last.clone()))
}

fn comp_plays(snapshot: &MetaSnapshot, matches: &[PlayerMatch]) -> Vec<CompPlay> {
    // BTreeMap: stable iteration, then a full sort with a final tie-break on the id.
    let mut groups: BTreeMap<Option<usize>, Vec<u8>> = BTreeMap::new();
    for m in matches {
        groups.entry(match_meta_comp(snapshot, m)).or_default().push(m.placement);
    }
    let mut plays: Vec<CompPlay> = groups
        .into_iter()
        .map(|(index, places)| {
            let comp = index.map(|i| &snapshot.comps[i]);
            CompPlay {
                comp_id: comp.map(|c| c.id.clone()),
                title: comp.map(|c| c.title.clone()).unwrap_or_else(|| "Ngoài meta / không rõ".into()),
                games: places.len() as u32,
                avg_place: mean(places.iter().map(|&p| p as f64)),
                top4: places.iter().filter(|&&p| (1..=4).contains(&p)).count() as u32,
                meta_avg_place: comp.map(|c| c.stats.avg_place),
                meta_tier: comp.map(|c| c.tier),
            }
        })
        .collect();
    plays.sort_by(|a, b| b.games.cmp(&a.games).then_with(|| a.avg_place.total_cmp(&b.avg_place)).then_with(|| a.comp_id.cmp(&b.comp_id)));
    plays
}