//! Numbers of the trait detail view: the trait as a whole (every breakpoint added up) and the
//! units / items that do best on its boards. Pure functions, unit-tested on synthetic answers.

use crate::meta_snapshot::{CompStats, TraitStat};
use crate::trait_detail_raw::TraitDetailRaw;
use crate::unit_detail_stats::{avg_of, sum_places};

/// A unit needs this share of the trait's boards to be listed (the explorer already drops rarer items).
const MIN_SHARE: f64 = 0.005;
const MIN_GAMES: u64 = 30;

/// One unit or item seen on the trait's boards.
#[derive(Debug, Clone, PartialEq)]
pub struct TraitPairRow {
    pub id: String,
    pub games: u64,
    /// 0..1 of the trait's boards.
    pub share: f64,
    pub avg_place: f64,
    /// Avg place with it − avg place of all the trait's boards (negative = better than usual).
    pub place_change: f64,
    pub top4: f64,
    /// Ranking key: bigger = better.
    pub score: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TraitDetailData {
    pub games: u64,
    pub avg_place: f64,
    /// Best first.
    pub units: Vec<TraitPairRow>,
    /// Best first; `None` when the items could not be loaded.
    pub items: Option<Vec<TraitPairRow>>,
}

/// All breakpoints of one trait added up: (stats, play rate). A board has one active breakpoint
/// per trait, so games and play rates just add. `None` without games.
pub fn all_breakpoints<'a>(stats: impl IntoIterator<Item = &'a TraitStat>) -> Option<(CompStats, f64)> {
    let (mut sum, mut play_rate) = (CompStats::default(), 0.);
    for t in stats {
        let n = t.stats.games;
        sum.games += n;
        sum.avg_place += t.stats.avg_place * n;
        sum.top4 += t.stats.top4 * n;
        sum.win += t.stats.win * n;
        play_rate += t.play_rate;
    }
    let n = sum.games;
    (n > 0.).then(|| (CompStats { games: n, avg_place: sum.avg_place / n, top4: sum.top4 / n, win: sum.win / n }, play_rate))
}

/// Scored rows, best first. The base is the average of all the trait's boards (not "the boards
/// without it"): a unit nearly every board fields leaves too few other boards to compare with.
fn rank_rows<'a>(rows: impl Iterator<Item = (&'a str, [u64; 8])>, total: u64, base_avg: f64) -> Vec<TraitPairRow> {
    let min_games = MIN_GAMES.max((total as f64 * MIN_SHARE) as u64);
    let rows: Vec<(&str, [u64; 8], u64)> = rows.map(|(id, places)| (id, places, sum_places(&places))).filter(|(_, _, n)| *n >= min_games).collect();
    let biggest = rows.iter().map(|r| r.2).max().unwrap_or(1) as f64;
    let mut out: Vec<TraitPairRow> = rows
        .into_iter()
        .map(|(id, places, games)| {
            let avg_place = avg_of(&places);
            let place_change = avg_place - base_avg;
            TraitPairRow {
                id: id.to_string(),
                games,
                // Two copies of a unit on one board count twice, so the raw share can pass 100%.
                share: (games as f64 / total.max(1) as f64).min(1.),
                avg_place,
                place_change,
                top4: places[..4].iter().sum::<u64>() as f64 / games as f64,
                // Same shape as the item holders: mostly the gain, a little for being common.
                score: -place_change * (games as f64 / biggest).powf(0.15),
            }
        })
        .collect();
    out.sort_by(|a, b| b.score.total_cmp(&a.score));
    out
}

/// Builds the view model. `known_unit` / `wanted_item` drop ids the view should not list
/// (unknown to the game data, components).
pub fn compute_trait_detail(raw: &TraitDetailRaw, known_unit: &dyn Fn(&str) -> bool, wanted_item: &dyn Fn(&str) -> bool) -> TraitDetailData {
    let places = raw.detail.overall.first().map(|o| o.places).unwrap_or_default();
    let (games, avg_place) = (sum_places(&places), avg_of(&places));
    if games == 0 {
        return TraitDetailData { items: raw.items.as_ref().map(|_| Vec::new()), ..Default::default() };
    }
    let units = rank_rows(raw.detail.units.iter().filter(|u| known_unit(&u.unit)).map(|u| (u.unit.as_str(), u.places)), games, avg_place);
    let items = raw
        .items
        .as_ref()
        .map(|rows| rank_rows(rows.iter().filter(|r| wanted_item(&r.id)).map(|r| (r.id.as_str(), r.stats.placements)), games, avg_place));
    TraitDetailData { games, avg_place, units, items }
}
