//! MetaTFT-style "match history insights" for the player page: placement trend, results by final
//! level / stage reached / patch / meta comp, top-4 and bottom-4 streaks and the best / worst game.
//! Pure — the UI recomputes it per filter change.

use crate::meta_snapshot::MetaSnapshot;
use crate::player_coaching_analysis::match_meta_comp;
use crate::player_profile::PlayerMatch;
use std::collections::BTreeMap;

/// Rounds in stage 1 (1-1 .. 1-4); every later stage has 7 rounds.
const STAGE1_ROUNDS: u8 = 4;
const ROUNDS_PER_STAGE: u8 = 7;
/// Window of the trend's rolling average (the game itself + 4 previous).
const TREND_WINDOW: usize = 5;

/// Stage label of a Riot round index: 1..=4 → "1-1".."1-4", 5 → "2-1", 11 → "2-7", 12 → "3-1"; 0 → "?".
pub fn round_label(round: u8) -> String {
    if round == 0 {
        return "?".into();
    }
    if round <= STAGE1_ROUNDS {
        return format!("1-{round}");
    }
    let off = round - STAGE1_ROUNDS - 1;
    format!("{}-{}", 2 + off / ROUNDS_PER_STAGE, off % ROUNDS_PER_STAGE + 1)
}

/// Stage number of a round index (1 for 1..=4, 2 for 5..=11, …); 0 for 0.
pub fn round_stage(round: u8) -> u8 {
    match round {
        0 => 0,
        1..=STAGE1_ROUNDS => 1,
        _ => 2 + (round - STAGE1_ROUNDS - 1) / ROUNDS_PER_STAGE,
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct TrendPoint {
    pub placement: u8,
    /// Mean of this and up to 4 previous games (chronological).
    pub rolling_avg: f64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Bucket {
    pub label: String,
    pub games: u32,
    pub avg_place: f64,
    /// 0..=100
    pub top4_rate: f64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct CompBucket {
    /// Index into `snapshot.comps`; `None` = boards matching no meta comp ("Ngoài meta").
    pub comp: Option<usize>,
    pub games: u32,
    pub avg_place: f64,
    /// 0..=100
    pub top4_rate: f64,
    /// The comp's meta average placement (`None` for off-meta).
    pub meta_avg_place: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Streaks {
    /// +n = last n games all top 4, -n = last n games all bottom 4, 0 = no games.
    pub current: i32,
    pub best_top4: u32,
    pub worst_bot4: u32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct HistoryInsights {
    /// Oldest → newest (input is newest-first).
    pub trend: Vec<TrendPoint>,
    /// By final level "Cấp 7", "Cấp 8", … ascending; level 0 skipped.
    pub by_level: Vec<Bucket>,
    /// By stage eliminated / finished: "Giai đoạn 3", … ascending; unknown skipped.
    pub by_stage: Vec<Bucket>,
    /// By patch ("19.1"), newest patch first; empty patch skipped.
    pub by_patch: Vec<Bucket>,
    /// Most played first (ties: better avg first); off-meta bucket (`comp: None`) included if any.
    pub comps: Vec<CompBucket>,
    pub streaks: Streaks,
    /// Index (into the input slice) of the best game: lowest placement, then biggest LP gain, then newest.
    pub best_game: Option<usize>,
    /// Index of the worst game: highest placement, then smallest LP delta, then newest.
    pub worst_game: Option<usize>,
}

/// Placements of a group of games → (games, avg place, top-4 rate 0..=100).
fn summarize(places: &[u8]) -> (u32, f64, f64) {
    let n = places.len() as f64;
    let avg = places.iter().map(|&p| p as f64).sum::<f64>() / n;
    let top4 = places.iter().filter(|&&p| p <= 4).count() as f64 * 100.0 / n;
    (places.len() as u32, avg, top4)
}

fn bucket(label: String, places: &[u8]) -> Bucket {
    let (games, avg_place, top4_rate) = summarize(places);
    Bucket { label, games, avg_place, top4_rate }
}

/// Numeric sort key of a patch: "19.1c" → [19, 1] (leading digits of each dot part).
fn patch_key(patch: &str) -> Vec<u32> {
    patch.split('.').map(|p| p.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0)).collect()
}

/// Longest run of consecutive `true`s.
fn longest_run(flags: impl Iterator<Item = bool>) -> u32 {
    let (mut best, mut run) = (0, 0);
    for f in flags {
        run = if f { run + 1 } else { 0 };
        best = best.max(run);
    }
    best
}

fn streaks(valid: &[&PlayerMatch]) -> Streaks {
    let Some(first) = valid.first() else { return Streaks::default() };
    let top = first.placement <= 4;
    let run = valid.iter().take_while(|m| (m.placement <= 4) == top).count() as i32;
    Streaks {
        current: if top { run } else { -run },
        best_top4: longest_run(valid.iter().map(|m| m.placement <= 4)),
        worst_bot4: longest_run(valid.iter().map(|m| m.placement > 4)),
    }
}

/// Only matches with placement 1..=8 count. Input is newest-first (as `filter_matches` returns).
pub fn history_insights(matches: &[&PlayerMatch], snapshot: &MetaSnapshot) -> HistoryInsights {
    let valid: Vec<&PlayerMatch> = matches.iter().copied().filter(|m| (1..=8).contains(&m.placement)).collect();
    if valid.is_empty() {
        return HistoryInsights::default();
    }
    let chrono: Vec<u8> = valid.iter().rev().map(|m| m.placement).collect();
    let trend = (0..chrono.len())
        .map(|i| {
            let window = &chrono[(i + 1).saturating_sub(TREND_WINDOW)..=i];
            TrendPoint { placement: chrono[i], rolling_avg: window.iter().map(|&p| p as f64).sum::<f64>() / window.len() as f64 }
        })
        .collect();

    let mut levels: BTreeMap<u8, Vec<u8>> = BTreeMap::new();
    let mut stages: BTreeMap<u8, Vec<u8>> = BTreeMap::new();
    let mut patches: BTreeMap<(Vec<u32>, String), Vec<u8>> = BTreeMap::new();
    let mut comps: BTreeMap<Option<usize>, Vec<u8>> = BTreeMap::new();
    for m in &valid {
        if m.level > 0 {
            levels.entry(m.level).or_default().push(m.placement);
        }
        if m.last_round > 0 {
            stages.entry(round_stage(m.last_round)).or_default().push(m.placement);
        }
        if !m.patch.is_empty() {
            patches.entry((patch_key(&m.patch), m.patch.clone())).or_default().push(m.placement);
        }
        comps.entry(match_meta_comp(snapshot, m)).or_default().push(m.placement);
    }
    let mut comps: Vec<CompBucket> = comps
        .into_iter()
        .map(|(comp, places)| {
            let (games, avg_place, top4_rate) = summarize(&places);
            let meta_avg_place = comp.and_then(|i| snapshot.comps.get(i)).map(|c| c.stats.avg_place);
            CompBucket { comp, games, avg_place, top4_rate, meta_avg_place }
        })
        .collect();
    comps.sort_by(|a, b| b.games.cmp(&a.games).then(a.avg_place.total_cmp(&b.avg_place)));

    // Indices refer to the caller's slice, so rank over it with the validity filter.
    let ranked = || matches.iter().enumerate().filter(|(_, m)| (1..=8).contains(&m.placement));
    // Unknown LP counts as 0 so an unranked game never out-ranks a big ranked win / loss.
    let best_game = ranked().min_by_key(|(i, m)| (m.placement, std::cmp::Reverse(m.lp_delta.unwrap_or(0)), *i)).map(|(i, _)| i);
    let worst_game = ranked().min_by_key(|(i, m)| (std::cmp::Reverse(m.placement), m.lp_delta.unwrap_or(0), *i)).map(|(i, _)| i);

    HistoryInsights {
        trend,
        by_level: levels.into_iter().map(|(l, p)| bucket(format!("Cấp {l}"), &p)).collect(),
        by_stage: stages.into_iter().map(|(s, p)| bucket(format!("Giai đoạn {s}"), &p)).collect(),
        by_patch: patches.into_iter().rev().map(|((_, label), p)| bucket(label, &p)).collect(),
        comps,
        streaks: streaks(&valid),
        best_game,
        worst_game,
    }
}
