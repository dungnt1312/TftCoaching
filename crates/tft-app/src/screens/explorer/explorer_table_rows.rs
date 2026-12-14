//! Rows of the picked Explorer tab before drawing: one shape for every table, so the min-games /
//! name / cost / kind filters and the column sorting are written once. Default order: most played.

use super::super::ExplorerScreen;
use super::explorer_row_labels::{comp_traits_text, split_name, trait_label};
use super::explorer_tabs::ExplorerTab;
use crate::ui::ui_table_sort::{SortCol, SortValue, SortableTables as _};
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::metatft_explorer_builds_comps::{BuildRow, ExactCompRow};
use tft_core::metatft_explorer_result::{ExplorerResult, ExplorerStats};
use tft_core::metatft_explorer_splits::{RANK_ORDER, SplitKind, SplitRow};
use tft_core::text_search::SearchKey;

/// What a row is about (its first column and what clicking it adds).
pub enum RowKind<'a> {
    Unit(&'a str),
    Item(&'a str),
    Trait(&'a str, u8),
    Build(&'a BuildRow),
    Comp(&'a ExactCompRow),
    Split(&'a SplitRow, SplitKind),
}

pub struct TableRow<'a> {
    pub kind: RowKind<'a>,
    pub name: String,
    /// Extra words the search box finds the row by (the units of a comp).
    words: String,
    pub stats: ExplorerStats,
    /// Placement with vs without the row.
    pub change: Option<f64>,
    /// Share of the reference games (0..1).
    pub share: f64,
    /// Units: average here minus the unit's usual average.
    pub delta: Option<f64>,
    /// Server / rank: play rate against everywhere.
    pub popularity: Option<f64>,
}

impl TableRow<'_> {
    fn sort_value(&self, col: SortCol) -> SortValue {
        match col {
            SortCol::Name => self.name_order(),
            SortCol::Change => self.change.into(),
            SortCol::MetaAvg => self.delta.into(),
            SortCol::Top4 => self.stats.top4.into(),
            SortCol::Win => self.stats.win.into(),
            SortCol::Play => self.popularity.into(),
            SortCol::Games => (self.stats.games as f64).into(),
            _ => self.stats.avg_place.into(),
        }
    }

    /// Levels by number, ranks Iron → Challenger, everything else by name (a trait without its count).
    fn name_order(&self) -> SortValue {
        let key = |row: &SplitRow| row.key.clone().unwrap_or_default();
        match &self.kind {
            RowKind::Split(row, SplitKind::Level) => key(row).parse::<f64>().ok().into(),
            RowKind::Split(row, SplitKind::Rank) => (RANK_ORDER.iter().position(|r| *r == key(row)).unwrap_or(RANK_ORDER.len()) as f64).into(),
            RowKind::Trait(_, tier) => SortValue::text(&format!("{} {tier:02}", self.name.split_once(' ').map_or(self.name.as_str(), |(_, name)| name))),
            _ => SortValue::text(&self.name),
        }
    }

    /// `search` is normalized text ("" = everything).
    fn passes(&self, min_games: u64, search: &str) -> bool {
        self.stats.games >= min_games && (search.is_empty() || SearchKey::new([self.name.as_str(), self.words.as_str()]).matches(search))
    }
}

/// Every row of the tab's table (unfiltered, API order).
fn raw_rows<'a>(tab: ExplorerTab, snapshot: &MetaSnapshot, result: &'a ExplorerResult) -> Vec<TableRow<'a>> {
    // Level / rank splits cover more boards than the query: compare them with their own total.
    let total = match tab {
        ExplorerTab::Level | ExplorerTab::Rank => ExplorerStats::sum(result.splits.iter().map(|r| &r.stats)),
        _ => result.stats,
    };
    let row = |kind: RowKind<'a>, name: String, stats: ExplorerStats| TableRow {
        kind,
        name,
        words: String::new(),
        stats,
        change: stats.change_vs_rest(&total),
        share: stats.games as f64 / total.games.max(1) as f64,
        delta: None,
        popularity: None,
    };
    match tab {
        ExplorerTab::Units => result
            .units
            .iter()
            .filter(|r| snapshot.units.contains_key(&r.id))
            .map(|r| {
                let usual = snapshot.unit_stats.iter().find(|s| s.id == r.id).map(|s| s.stats.avg_place);
                TableRow { delta: usual.map(|avg| r.stats.avg_place - avg), ..row(RowKind::Unit(&r.id), snapshot.unit_name(&r.id), r.stats) }
            })
            .collect(),
        ExplorerTab::Items => {
            result.items.iter().filter(|r| snapshot.items.contains_key(&r.id)).map(|r| row(RowKind::Item(&r.id), snapshot.item_name(&r.id), r.stats)).collect()
        }
        ExplorerTab::Traits => {
            result.traits.iter().filter(|r| snapshot.traits.contains_key(&r.id)).map(|r| row(RowKind::Trait(&r.id, r.tier), trait_label(snapshot, &r.id, r.tier), r.stats)).collect()
        }
        ExplorerTab::Builds => result.builds.iter().map(|b| row(RowKind::Build(b), b.items.iter().map(|i| snapshot.item_name(i)).collect::<Vec<_>>().join(", "), b.stats)).collect(),
        ExplorerTab::Comps => result
            .exact_comps
            .iter()
            .map(|c| {
                let words = c.units.iter().map(|u| snapshot.unit_name(u)).collect::<Vec<_>>().join(" ");
                TableRow { words, ..row(RowKind::Comp(c), comp_traits_text(snapshot, &c.traits).join(" "), c.stats) }
            })
            .collect(),
        ExplorerTab::ExtraTraits | ExplorerTab::Server | ExplorerTab::Rank | ExplorerTab::Level => {
            result.splits.iter().map(|r| TableRow { popularity: r.popularity, ..row(RowKind::Split(r, result.split), split_name(r, result.split, snapshot), r.stats) }).collect()
        }
        ExplorerTab::Games => Vec::new(),
    }
}

impl ExplorerScreen {
    /// Rows of the picked tab that pass the tool row's filters, in the chosen order.
    pub(crate) fn table_rows<'a>(&self, snapshot: &MetaSnapshot, result: &'a ExplorerResult) -> Vec<TableRow<'a>> {
        let mut rows = raw_rows(self.tab, snapshot, result);
        rows.retain(|r| {
            r.passes(self.min_games_value, &self.table_query)
                && match r.kind {
                    RowKind::Unit(id) => self.costs.is_empty() || self.costs.contains(&snapshot.unit_cost(id)),
                    RowKind::Item(id) => self.item_kind.is_none_or(|k| snapshot.items.get(id).is_some_and(|i| i.kind == k)),
                    _ => true,
                }
        });
        // Ranks and levels read best in their natural order.
        if !matches!(self.tab, ExplorerTab::Rank | ExplorerTab::Level) {
            rows.sort_by_key(|r| std::cmp::Reverse(r.stats.games));
        }
        self.table_sorts().sort_rows(self.tab.table_id(), &mut rows, TableRow::sort_value);
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::{ExplorerTab, raw_rows};
    use std::collections::HashMap;
    use tft_core::meta_snapshot::{CompStats, EntityStat, MetaSnapshot, UnitInfo};
    use tft_core::metatft_explorer_result::{BreakdownRow, ExplorerResult, ExplorerStats};

    #[test]
    fn unit_rows_carry_change_share_and_delta() {
        let unit = |name: &str| UnitInfo { name: name.into(), ..Default::default() };
        let snapshot = MetaSnapshot {
            units: HashMap::from([("L".into(), unit("Leona")), ("V".into(), unit("Vi"))]),
            unit_stats: vec![EntityStat { id: "L".into(), stats: CompStats { avg_place: 4., ..Default::default() }, ..Default::default() }],
            ..Default::default()
        };
        let row = |id: &str, counts: &[u64]| BreakdownRow { id: id.into(), tier: 0, stats: ExplorerStats::from_counts(counts) };
        let result = ExplorerResult {
            stats: ExplorerStats::from_counts(&[60, 0, 0, 40]),
            units: vec![row("L", &[50]), row("V", &[0, 0, 0, 10]), row("Unknown", &[1])],
            ..Default::default()
        };
        let rows = raw_rows(ExplorerTab::Units, &snapshot, &result);
        assert_eq!(rows.len(), 2, "units the app does not know are skipped");
        // With Leona: 1.0; without: (10×1 + 40×4) / 50 = 3.4.
        assert!((rows[0].change.unwrap() + 2.4).abs() < 1e-9);
        assert_eq!((rows[0].share, rows[0].delta, rows[1].delta), (0.5, Some(-3.), None));
        let names = |min: u64, search: &str| rows.iter().filter(|r| r.passes(min, search)).map(|r| r.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(20, ""), ["Leona"]);
        assert_eq!(names(0, "vi"), ["Vi"]);
    }
}
