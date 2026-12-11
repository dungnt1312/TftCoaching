//! Parts of the "Khám phá" page. `ExplorerScreen` (in `explorer_screen.rs`) owns the query +
//! request state; these modules mutate it, fetch (`explorer_actions`) and render it:
//! `explorer_query_bar` (chips + add buttons), `explorer_picker` (search / star / tier pickers),
//! `explorer_result_header` (games, avg place, top 4, win, placement bars), `explorer_tables`
//! (clickable "add to the query" breakdowns), `explorer_builds_comps_tables` (item sets of the
//! first unit + exact boards of N units), `explorer_splits_table` (+1 traits / server / rank) and
//! `explorer_boards` (comps + recent boards).

use tft_core::metatft_explorer_result::{CompShare, ExplorerResult};

pub mod explorer_actions;
pub mod explorer_boards;
pub mod explorer_builds_comps_tables;
pub mod explorer_dev_query;
pub mod explorer_picker;
pub mod explorer_query_bar;
pub mod explorer_result_header;
pub mod explorer_splits_table;
pub mod explorer_tables;

/// A loaded query: the API result plus the meta comps its sample boards fall into.
pub struct ExplorerView {
    pub result: ExplorerResult,
    pub comps: Vec<CompShare>,
}
