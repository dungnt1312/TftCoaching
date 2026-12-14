//! Pure read-outs of a `MatchTimeline` for the match modal: win rate + top damage unit per part of
//! the game, streaks, rolls, the round that hurt most, the lobby's standing per round and the
//! round-based notes of "Phân tích".

use crate::match_analysis::{AnalysisNote, NoteTone};
use crate::match_timeline::{MatchTimeline, RoundOutcome, Standing, TimelineRound};
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap};

/// Parts of a game: (label, first stage, last stage).
const PHASES: [(&str, u8, u8); 3] = [("Giai đoạn 2", 2, 2), ("Giai đoạn 3–4", 3, 4), ("Giai đoạn 5+", 5, u8::MAX)];
/// Shortest streak worth a note.
const STREAK_NOTE: usize = 4;
/// Holding at least this much gold …
const HOARD_GOLD: u32 = 60;
/// … with at most this much health is called out.
const HOARD_HEALTH: u32 = 40;

/// The champion that dealt the most damage over a phase.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PhaseMvp {
    pub unit: String,
    /// Average per fight it took part in.
    pub average: u32,
    pub best: u32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PhaseStats {
    pub label: &'static str,
    /// Fights against players with a known result, and how many were won.
    pub fights: u32,
    pub wins: u32,
    pub mvp: Option<PhaseMvp>,
}

/// Consecutive PVP results: indices into `rounds` (inclusive) and how many fights.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Streak {
    pub from: usize,
    pub to: usize,
    pub fights: usize,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct TimelineSummary {
    /// Only phases the game reached.
    pub phases: Vec<PhaseStats>,
    pub rolls: u32,
    /// (level, rolls at that level), most rolls first.
    pub rolls_by_level: Vec<(u8, u32)>,
    /// Round index with the most gold kept.
    pub richest: Option<usize>,
    pub win_streak: Option<Streak>,
    pub loss_streak: Option<Streak>,
    /// PVP loss that cost the most health.
    pub worst_loss: Option<usize>,
    /// Average time spent scouting per PVP round.
    pub scouting_ms: u32,
}

pub fn summarize_timeline(t: &MatchTimeline) -> TimelineSummary {
    let mut by_level: BTreeMap<u8, u32> = BTreeMap::new();
    for r in t.rounds.iter().filter(|r| r.rolls > 0) {
        *by_level.entry(r.level).or_default() += r.rolls;
    }
    let mut rolls_by_level: Vec<(u8, u32)> = by_level.into_iter().collect();
    rolls_by_level.sort_by_key(|&(_, rolls)| Reverse(rolls));
    // Ties keep the earlier round (`max_by_key` alone would return the last one).
    let first_max = |value: &dyn Fn(&TimelineRound) -> u32| {
        t.rounds.iter().enumerate().map(|(i, r)| (value(r), Reverse(i))).filter(|(v, _)| *v > 0).max().map(|(_, Reverse(i))| i)
    };
    let pvp = t.rounds.iter().filter(|r| r.pvp).count() as u32;
    TimelineSummary {
        phases: PHASES.iter().filter_map(|&(label, from, to)| phase(&t.rounds, label, from, to)).collect(),
        rolls: t.rounds.iter().map(|r| r.rolls).sum(),
        rolls_by_level,
        richest: first_max(&|r| r.gold.unwrap_or(0)),
        win_streak: longest_streak(&t.rounds, RoundOutcome::Win),
        loss_streak: longest_streak(&t.rounds, RoundOutcome::Loss),
        worst_loss: first_max(&|r| if r.pvp && r.outcome == Some(RoundOutcome::Loss) { r.health_lost() } else { 0 }),
        scouting_ms: t.rounds.iter().filter(|r| r.pvp).map(|r| r.scouting_ms).sum::<u32>() / pvp.max(1),
    }
}

fn phase(rounds: &[TimelineRound], label: &'static str, from: u8, to: u8) -> Option<PhaseStats> {
    let fights: Vec<&TimelineRound> = rounds.iter().filter(|r| r.pvp && (from..=to).contains(&r.stage())).collect();
    if fights.is_empty() {
        return None;
    }
    // unit → damage of each fight it took part in.
    let mut damage: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
    for r in &fights {
        // Two copies of a champion count as one entry of the fight.
        let mut fight: BTreeMap<&str, u32> = BTreeMap::new();
        for d in &r.damage {
            *fight.entry(&d.unit).or_default() += d.total;
        }
        for (unit, total) in fight {
            damage.entry(unit).or_default().push(total);
        }
    }
    let mvp = damage.into_iter().map(|(unit, d)| (d.iter().sum::<u32>(), unit, d)).filter(|(sum, ..)| *sum > 0).max_by_key(|(sum, ..)| *sum);
    Some(PhaseStats {
        label,
        fights: fights.iter().filter(|r| r.outcome.is_some()).count() as u32,
        wins: fights.iter().filter(|r| r.outcome == Some(RoundOutcome::Win)).count() as u32,
        mvp: mvp.map(|(sum, unit, d)| PhaseMvp { unit: unit.to_string(), average: sum / d.len().max(1) as u32, best: d.iter().copied().max().unwrap_or(0) }),
    })
}

/// Longest run of `wanted` over PVP rounds; monster rounds do not break it, unknown results do.
fn longest_streak(rounds: &[TimelineRound], wanted: RoundOutcome) -> Option<Streak> {
    let mut best: Option<Streak> = None;
    let mut run: Option<Streak> = None;
    for (i, r) in rounds.iter().enumerate().filter(|(_, r)| r.pvp) {
        run = (r.outcome == Some(wanted)).then(|| match run {
            Some(s) => Streak { to: i, fights: s.fights + 1, ..s },
            None => Streak { from: i, to: i, fights: 1 },
        });
        if run.map_or(0, |s| s.fights) > best.map_or(0, |s| s.fights) {
            best = run;
        }
    }
    best
}

/// One player's line over the rounds; it ends with the round they went out in.
#[derive(Debug, Clone, PartialEq)]
pub struct StandingLine {
    pub riot_id: String,
    /// (round index, health, place 1..=8).
    pub points: Vec<(usize, u32, u8)>,
}

/// Health and place of every player per round from stage 2 on. Equal health is ordered by the
/// final placement (`final_place`, by Riot ID), so lines do not jump at random.
pub fn standing_lines(t: &MatchTimeline, final_place: &dyn Fn(&str) -> Option<u8>) -> Vec<StandingLine> {
    let mut lines: Vec<StandingLine> = Vec::new();
    let mut slots: HashMap<&str, usize> = HashMap::new();
    for (i, round) in t.rounds.iter().enumerate().filter(|(_, r)| r.stage() >= 2) {
        let mut order: Vec<&Standing> = round.standings.iter().collect();
        order.sort_by_key(|s| (Reverse(s.health), final_place(&s.riot_id).unwrap_or(u8::MAX)));
        for (place, s) in order.into_iter().enumerate() {
            let slot = *slots.entry(&s.riot_id).or_insert_with(|| {
                lines.push(StandingLine { riot_id: s.riot_id.clone(), points: Vec::new() });
                lines.len() - 1
            });
            let already_out = lines[slot].points.last().is_some_and(|&(_, health, _)| health == 0);
            if !already_out {
                lines[slot].points.push((i, s.health, place as u8 + 1));
            }
        }
    }
    lines
}

/// Round-based notes, added after the end-of-game ones.
pub fn timeline_notes(t: &MatchTimeline) -> Vec<AnalysisNote> {
    let s = summarize_timeline(t);
    let mut out = Vec::new();
    let mut note = |tone: NoteTone, text: String| out.push(AnalysisNote { tone, text });
    let span = |s: Streak| (t.rounds[s.from].label.as_str(), t.rounds[s.to].label.as_str());
    if let Some(l) = s.loss_streak.filter(|l| l.fights >= STREAK_NOTE) {
        let lost: u32 = t.rounds[l.from..=l.to].iter().map(|r| r.health_lost()).sum();
        let (from, to) = span(l);
        note(NoteTone::Bad, format!("Thua liền {} trận từ vòng {from} đến {to}, mất {lost} máu.", l.fights));
    }
    if let Some(w) = s.win_streak.filter(|w| w.fights >= STREAK_NOTE) {
        let (from, to) = span(w);
        note(NoteTone::Good, format!("Thắng liền {} trận từ vòng {from} đến {to}.", w.fights));
    }
    // The richest moment while already low: gold that should have become board strength.
    let low = t.rounds.iter().filter(|r| r.health > 0 && r.health <= HOARD_HEALTH);
    if let Some((gold, r)) = low.filter_map(|r| Some((r.gold.filter(|g| *g >= HOARD_GOLD)?, r))).max_by_key(|(gold, _)| *gold) {
        note(NoteTone::Warn, format!("Vòng {}: còn {} máu mà giữ tới {gold} vàng — nên roll / lên cấp sớm hơn.", r.label, r.health));
    }
    if let Some(r) = s.worst_loss.map(|i| &t.rounds[i]) {
        let who = if r.opponent.is_empty() { String::new() } else { format!(" trước {}", r.opponent_name()) };
        note(NoteTone::Info, format!("Thua nặng nhất: vòng {}{who}, mất {} máu.", r.label, r.health_lost()));
    }
    out
}
