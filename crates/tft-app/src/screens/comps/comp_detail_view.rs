//! The one comp detail of the app: a tab strip ("Triển khai", "Tướng & Trang Bị", "Tộc/Hệ & Số
//! Liệu", "Lõi & Ghi chú pro", "Khắc Chế") and the active tab's body. The "Triển khai" modal embeds
//! it. The owner loads the
//! comp's `comp_details` and pushes them in (`set_details`); this view keeps the tab / board-tab
//! state and builds the game plan (`tft_core::comp_playbook`). The player's own record comes from
//! the shared `player_history_cache`.

use super::compact_detail_tabs::CompactTab;
use super::detail_tabs::DetailTab;
use super::tab_options::BoardView;
use crate::player_history_cache::ensure_player_history;
use crate::ui::ui_table_sort::{SortableTables, TableSorts};
use gpui_kit::component::v_flex;
use gpui_kit::*;
use std::rc::Rc;
use tft_core::comp_details::CompDetails;
use tft_core::comp_playbook::{PlaybookPlan, build_playbook};
use tft_core::meta_snapshot::{MetaComp, MetaSnapshot};

/// What the owner must do for the view.
pub enum CompDetailEvent {
    /// "Thử lại" after a failed detail load.
    Retry(String),
    /// A comp clicked inside the detail (counters): show that comp.
    OpenComp(String),
}

pub struct CompDetailView {
    pub(crate) snapshot: Rc<MetaSnapshot>,
    pub(crate) comp_id: String,
    pub(crate) details: Option<Rc<CompDetails>>,
    /// Last load failure (shown with "Thử lại" while no detail is there).
    pub(crate) load_error: Option<String>,
    pub(crate) tab: DetailTab,
    /// Board tab of "Triển khai" (`None` = early boards, else the most common final level).
    pub(crate) board_view: Option<BoardView>,
    /// Built when the snapshot or the detail changes, not per frame.
    pub(crate) plan: PlaybookPlan,
    /// In-game pinned window: the four compact tabs (`compact_detail_tabs`) instead of the modal's.
    pub(crate) compact: bool,
    pub(crate) compact_tab: CompactTab,
    /// Column order the user picked per table.
    sorts: TableSorts,
}

impl SortableTables for CompDetailView {
    fn table_sorts(&self) -> &TableSorts {
        &self.sorts
    }
    fn table_sorts_mut(&mut self) -> &mut TableSorts {
        &mut self.sorts
    }
}

impl EventEmitter<CompDetailEvent> for CompDetailView {}

impl CompDetailView {
    pub fn new(snapshot: Rc<MetaSnapshot>, comp_id: &str, details: Option<Rc<CompDetails>>, cx: &mut Context<Self>) -> Self {
        ensure_player_history(&snapshot.set_name, cx);
        let mut view = Self { snapshot, comp_id: comp_id.to_string(), details, load_error: None, tab: DetailTab::initial(), board_view: None, plan: PlaybookPlan::default(), compact: false, compact_tab: CompactTab::Levels, sorts: TableSorts::default() };
        view.rebuild_plan();
        view
    }

    /// The compact four-tab variant shown in the in-game pinned window.
    pub fn new_compact(snapshot: Rc<MetaSnapshot>, comp_id: &str, details: Option<Rc<CompDetails>>, cx: &mut Context<Self>) -> Self {
        // Dev aid like `TFT_COMP_TAB`: `TFT_COMPACT_TAB=0..3` opens that compact tab first.
        let tab = cfg!(debug_assertions).then(|| std::env::var("TFT_COMPACT_TAB").ok()).flatten().and_then(|v| v.parse::<usize>().ok()).and_then(|i| CompactTab::ALL.get(i).copied());
        Self { compact: true, compact_tab: tab.unwrap_or(CompactTab::Levels), ..Self::new(snapshot, comp_id, details, cx) }
    }

    pub fn comp_id(&self) -> &str {
        &self.comp_id
    }

    pub(crate) fn comp(&self) -> Option<&MetaComp> {
        self.snapshot.comps.iter().find(|c| c.id == self.comp_id)
    }

    pub fn set_snapshot(&mut self, snapshot: Rc<MetaSnapshot>, cx: &mut Context<Self>) {
        ensure_player_history(&snapshot.set_name, cx);
        self.snapshot = snapshot;
        self.rebuild_plan();
        cx.notify();
    }

    /// The owner's latest load state; a no-op when nothing changed (safe to call every frame).
    pub fn set_details(&mut self, details: Option<Rc<CompDetails>>, error: Option<String>, cx: &mut Context<Self>) {
        let same = match (&self.details, &details) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if same && self.load_error == error {
            return;
        }
        if self.details.is_none() && details.is_some() {
            // First detail of this comp: start on the default board tab.
            self.board_view = None;
        }
        self.details = details;
        self.load_error = error;
        self.rebuild_plan();
        cx.notify();
    }

    /// Alt+1..5 (0-based; out of range is ignored).
    pub fn select_tab(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(&tab) = DetailTab::ALL.get(index) {
            self.tab = tab;
            cx.notify();
        }
    }

    fn rebuild_plan(&mut self) {
        let snapshot = self.snapshot.clone();
        self.plan = match self.comp() {
            Some(comp) => build_playbook(&snapshot, comp, self.details.as_deref()),
            None => PlaybookPlan::default(),
        };
    }
}

impl Render for CompDetailView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let snapshot = self.snapshot.clone();
        let Some(comp) = snapshot.comps.iter().find(|c| c.id == self.comp_id) else { return div() };
        if self.compact {
            return self.render_compact(&snapshot, comp, cx);
        }
        v_flex().gap(px(12.)).child(self.render_tab_bar(cx)).child(self.render_tab_body(&snapshot, comp, cx))
    }
}
