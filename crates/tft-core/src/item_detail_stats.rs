//! Numbers of the item detail view ("MetaTFT item page"): headline avg place / pick rate with the
//! change vs the previous patch, best holders (place change against the unit's games WITHOUT the
//! item, as MetaTFT computes it), performance by stage and the holders of each stage.
//! Pure functions, unit-tested against a trimmed real response.

use crate::item_detail_raw::ItemDetailRaw;
use crate::unit_detail_stats::{PatchDelta, TrendPoint, avg_of, sum_places, trend_and_delta_of};

/// A holder needs this share of the item's boards to be listed (drops 3-game noise).
const MIN_HOLDER_SHARE: f64 = 0.002;
const MIN_HOLDER_GAMES: u64 = 30;

/// One unit that ended games holding the item.
#[derive(Debug, Clone, PartialEq)]
pub struct HolderRow {
    pub unit: String,
    pub games: u64,
    pub avg_place: f64,
    /// Avg place with the item − avg place of the unit's other games (negative = item helps).
    pub place_change: f64,
    /// 0..1: share of the unit's games where it held the item (MetaTFT's "Play Rate").
    pub play_rate: f64,
    /// 0..1: share of the item's boards that were on this unit.
    pub item_share: f64,
    pub top4: f64,
    pub win: f64,
    /// Ranking key: bigger = better holder.
    pub score: f64,
}

/// Rounds of one stage in which some unit held the item.
#[derive(Debug, Clone, PartialEq)]
pub struct StageRow {
    pub stage: u8,
    pub rounds: u64,
    /// 0..1 rounds won while holding the item.
    pub round_win: f64,
    /// Round win rate of every board in that stage (the baseline to compare with).
    pub base_round_win: f64,
    /// 0..1 of all boards of that stage (None when MetaTFT sent no total for the stage).
    pub play_rate: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StageHolder {
    pub unit: String,
    pub stage: u8,
    pub rounds: u64,
    pub round_win: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ItemDetailData {
    /// Boards holding the item over the whole window, and their placements.
    pub games: u64,
    pub avg_place: f64,
    pub top4: f64,
    pub win: f64,
    /// Latest day's avg place / pick rate (what MetaTFT's header shows) and their change.
    pub latest_avg_place: Option<f64>,
    pub pick_rate: Option<f64>,
    pub delta: Option<PatchDelta>,
    /// Best first.
    pub holders: Vec<HolderRow>,
    /// Stage 2..
    pub stages: Vec<StageRow>,
    /// Per stage, most rounds first.
    pub stage_holders: Vec<StageHolder>,
    /// Oldest day first (`day` counts back from today).
    pub trend: Vec<TrendPoint>,
}

fn ratio(a: u64, b: u64) -> f64 {
    if b == 0 { 0. } else { a as f64 / b as f64 }
}

impl ItemDetailData {
    /// Holders of one stage, most rounds first.
    pub fn holders_at(&self, stage: u8) -> impl Iterator<Item = &StageHolder> {
        self.stage_holders.iter().filter(move |h| h.stage == stage)
    }
}

/// Builds the whole view model. `known_unit` drops units the game data does not know (blank icon).
pub fn compute_item_detail(raw: &ItemDetailRaw, known_unit: &dyn Fn(&str) -> bool) -> ItemDetailData {
    let d = &raw.detail;
    // Whole-window placements of the item.
    let mut places = [0u64; 8];
    for day in &d.dates {
        for (slot, n) in places.iter_mut().zip(day.places) {
            *slot += n;
        }
    }
    let games = sum_places(&places);
    // Headline = the newest patch's latest day (on patch-change days the old patch is ignored).
    let (trend, headline, delta) = trend_and_delta_of(&d.dates, &d.games, 1.);
    let (latest_avg_place, pick_rate) = (headline.map(|h| h.0), headline.map(|h| h.1));

    let item_boards: u64 = d.units.iter().map(|u| sum_places(&u.places)).sum();
    let min_games = MIN_HOLDER_GAMES.max((item_boards as f64 * MIN_HOLDER_SHARE) as u64);
    let biggest = d.units.iter().map(|u| sum_places(&u.places)).max().unwrap_or(1).max(1) as f64;
    let mut holders: Vec<HolderRow> = d
        .units
        .iter()
        .filter(|u| known_unit(&u.unit))
        .filter_map(|u| {
            let n = sum_places(&u.places);
            if n < min_games {
                return None;
            }
            // Without the unit's games without the item there is nothing to compare against.
            let overall = d.units_overall.iter().find(|o| o.unit == u.unit)?.places;
            let on = sum_places(&overall);
            if on <= n {
                return None;
            }
            let avg = avg_of(&u.places);
            let rest = (avg_of(&overall) * on as f64 - avg * n as f64) / (on - n) as f64;
            let change = avg - rest;
            Some(HolderRow {
                unit: u.unit.clone(),
                games: n,
                avg_place: avg,
                place_change: change,
                play_rate: ratio(n, on),
                item_share: ratio(n, item_boards),
                top4: ratio(u.places[..4].iter().sum(), n),
                win: ratio(u.places[0], n),
                // Mostly the gain; a little bonus for being a common holder so 40-game flukes sink.
                score: -change * (n as f64 / biggest).powf(0.15),
            })
        })
        .collect();
    holders.sort_by(|a, b| b.score.total_cmp(&a.score));

    let s = &raw.stages;
    let mut stages: Vec<StageRow> = s
        .stage
        .iter()
        .filter(|r| r.stage >= 1 && r.count > 0)
        .map(|r| {
            let base = s.stage_games.iter().find(|g| g.stage == r.stage);
            StageRow {
                stage: r.stage,
                rounds: r.count,
                round_win: ratio(r.win, r.count),
                base_round_win: base.map_or(0., |b| ratio(b.win, b.count)),
                play_rate: base.filter(|b| b.count > 0).map(|b| ratio(r.count, b.count)),
            }
        })
        .collect();
    stages.sort_by_key(|r| r.stage);
    let mut stage_holders: Vec<StageHolder> = s
        .units_stage
        .iter()
        .filter(|u| u.stage >= 1 && u.count > 0 && known_unit(&u.unit))
        .map(|u| StageHolder { unit: u.unit.clone(), stage: u.stage, rounds: u.count, round_win: ratio(u.win, u.count) })
        .collect();
    stage_holders.sort_by(|a, b| a.stage.cmp(&b.stage).then(b.rounds.cmp(&a.rounds)));

    ItemDetailData {
        games,
        avg_place: avg_of(&places),
        top4: ratio(places[..4].iter().sum(), games),
        win: ratio(places[0], games),
        latest_avg_place,
        pick_rate,
        delta,
        holders,
        stages,
        stage_holders,
        trend,
    }
}
