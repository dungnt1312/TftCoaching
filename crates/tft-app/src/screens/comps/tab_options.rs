//! "Tùy Chọn & Bắt Đầu": MetaTFT's first tab, two columns. Left, board tabs (early game / final
//! level N with its share) listing the boards players run in a scrolling list; right, the hex
//! positioning board, the levelling steps and the shopping priority (see `tab_options_boards` /
//! `tab_options_sidebar`).

use super::comp_augments_view::augment_column;
use super::comp_detail_view::CompDetailView;
use gpui_kit::component::h_flex;
use gpui_kit::*;
use tft_core::comp_details::CompDetails;
use tft_core::meta_snapshot::{MetaComp, MetaSnapshot};

/// Width of the right column (positioning board sizing derives from it).
pub const SIDEBAR_W: f32 = 380.;

/// Which boards the left column lists.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BoardView {
    /// Boards players run at levels 4-7, with their round win rate.
    Early,
    /// Final boards of a level (best alternatives by MetaTFT's score).
    Level(u8),
}

/// Highest board level with a tab (TFT boards cap at 10; MetaTFT sometimes lists a stray level 11).
pub const MAX_LEVEL_TAB: u8 = 10;

/// Final levels that get a tab: data present and a real level, ascending.
pub fn level_tabs(d: &CompDetails) -> Vec<u8> {
    d.options.iter().filter(|(l, rows)| **l <= MAX_LEVEL_TAB && !rows.is_empty()).map(|(l, _)| *l).collect()
}

/// The most played final level that has board variants, else the highest level available.
fn default_level(d: &CompDetails) -> Option<u8> {
    let tabs = level_tabs(d);
    d.final_levels
        .iter()
        .filter(|l| tabs.contains(&l.level))
        .max_by(|a, b| a.games.total_cmp(&b.games))
        .map(|l| l.level)
        .or_else(|| tabs.last().copied())
}

/// Early boards first (MetaTFT's default), else the most common final level.
pub fn default_view(d: &CompDetails) -> Option<BoardView> {
    if !d.early.is_empty() { Some(BoardView::Early) } else { default_level(d).map(BoardView::Level) }
}

/// Cheapest champions first, like the in-game planner.
pub fn by_cost(snapshot: &MetaSnapshot, units: &[String]) -> Vec<String> {
    let mut sorted = units.to_vec();
    sorted.sort_by_key(|u| (snapshot.unit_cost(u), snapshot.unit_name(u)));
    sorted
}

impl CompDetailView {
    pub(crate) fn render_options_tab(&self, snapshot: &MetaSnapshot, comp: &MetaComp, d: &CompDetails, cx: &mut Context<Self>) -> Div {
        // "Triển khai": boards by stage + positioning / levelling / shopping, then the plan extras.
        let top = h_flex()
            .flex_none()
            .items_start()
            .gap(px(14.))
            .child(self.render_board_column(snapshot, comp, d, cx).flex_1().min_w_0())
            .child(self.render_options_sidebar(snapshot, comp, d, cx))
            .children(augment_column(snapshot, &d.augments, cx));
        gpui_kit::component::v_flex().flex_none().gap(px(14.)).child(top).child(self.render_plan_extras(snapshot, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::{BoardView, default_view};
    use tft_core::comp_details::CompDetails;
    use tft_core::comp_details::{BoardOption, EarlyBoard, FinalLevel};

    fn level(level: u8, games: f64) -> FinalLevel {
        let mut l = FinalLevel::default();
        l.level = level;
        l.games = games;
        l
    }

    #[test]
    fn level_tabs_skip_stray_levels_above_ten() {
        let mut d = CompDetails::default();
        d.options.insert(9, vec![BoardOption::default()]);
        d.options.insert(10, vec![BoardOption::default()]);
        d.options.insert(11, vec![BoardOption::default()]);
        d.options.insert(7, vec![]);
        assert_eq!(super::level_tabs(&d), [9, 10]);
    }

    #[test]
    fn default_view_prefers_early_then_most_played_level() {
        let mut d = CompDetails::default();
        assert_eq!(default_view(&d), None);
        d.options.insert(8, vec![BoardOption::default()]);
        d.options.insert(9, vec![BoardOption::default()]);
        d.final_levels.push(level(8, 10.));
        d.final_levels.push(level(9, 50.));
        assert_eq!(default_view(&d), Some(BoardView::Level(9)));
        d.early.insert(5, vec![EarlyBoard::default()]);
        assert_eq!(default_view(&d), Some(BoardView::Early));
    }
}
