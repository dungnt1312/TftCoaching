//! Parts of the "Khám phá" page, laid out like MetaTFT's Data Explorer: ONE scrolling page with a
//! filter card, the query's results and tabs of full-width tables. No scroll area sits inside
//! another: GPUI gives a wheel event to every nested scroll area at once, so inner tables and the
//! page would move together.
//! `ExplorerScreen` (in `explorer_screen.rs`) owns the query + request state; these modules mutate
//! it, fetch (`explorer_actions`) and render it:
//! - filters: `explorer_filter_panel` (card + search box), `explorer_filter_search` (what the box
//!   finds + its dropdown), `explorer_filter_cards` (one card per condition), `explorer_bookmarks_panel`
//!   (saved + recent filter sets), `explorer_condition_labels` (condition text);
//! - results: `explorer_result_header` (conditions, overall numbers, placement bars), `explorer_tabs`
//!   (tab strip + tool row), `explorer_table_rows` (rows of the picked tab: filters, order),
//!   `explorer_table_view` (the shared table), `explorer_row_labels` (first column),
//!   `explorer_stat_cells` (number columns), `explorer_games_tab` (comps + recent boards).

use tft_core::metatft_explorer_result::{CompShare, ExplorerResult};

pub mod explorer_actions;
pub mod explorer_bookmarks_panel;
pub mod explorer_condition_labels;
pub mod explorer_dev_query;
pub mod explorer_filter_cards;
pub mod explorer_filter_panel;
pub mod explorer_filter_search;
pub mod explorer_games_tab;
pub mod explorer_result_header;
pub mod explorer_row_labels;
pub mod explorer_stat_cells;
pub mod explorer_table_rows;
pub mod explorer_table_view;
pub mod explorer_tabs;

/// A loaded query: the API result plus the meta comps its sample boards fall into.
pub struct ExplorerView {
    pub result: ExplorerResult,
    pub comps: Vec<CompShare>,
}
