//! "Đội hình" tab, MetaTFT-style: ONE full-width list of comp rows (tier, title, levelling,
//! difficulty, trait badges, units with items, avg place / pick / win / top 4). Clicking a row
//! opens the comp's "Triển khai" modal (`comp_playbook_modal`); details are prefetched here for the
//! augment filter and search (see `comps/`). The filtered + sorted list is cached in the struct and rebuilt only when its
//! inputs change.

use crate::comp_view_parts::new_search_input;
use crate::screens::builder_screen::BuilderScreen;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::*;
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use tft_core::comp_details::CompDetails;
use tft_core::comp_filter_facts::{AugmentMentions, CompFacts};
use tft_core::comp_quick_filter::CompQuickFilter;
use tft_core::comp_search_suggest::Section;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::meta_stats_filter::StatsFilter;
use tft_core::metatft_games_summary::GamesSummary;
use tft_core::text_search::{SearchKey, normalize};

#[path = "comps/mod.rs"]
pub(crate) mod comps;

/// "Xem trong Đội hình" link button for the other pages (pre-filtered comps list).
pub use comps::hub_row_parts::comps_link_button;

use comps::detail_loader::DetailState;
use comps::list_model::{SortKey, search_key};
use comps::my_comps_tab::CompsTab;

pub struct CompsScreen {
    /// "Đội hình meta" or "Đội hình của tôi".
    pub(crate) tab: CompsTab,
    /// Shared builder page: owns the saved teams listed in "Đội hình của tôi".
    pub(crate) builder: Entity<BuilderScreen>,
    _builder_observer: Subscription,
    snapshot: Option<Rc<MetaSnapshot>>,
    search: Entity<InputState>,
    /// Search text normalized with `text_search::normalize` (accent-free, lowercase).
    query: String,
    /// Keyboard cursor (Up/Down); highlighted with an accent border.
    selected: Option<String>,
    sort: SortKey,
    /// Flipped sort direction ("Sắp xếp" arrow): worst first instead of best first.
    sort_reversed: bool,
    /// The global stats filter (queue / patch / days / rank) as the root last pushed it.
    data_filter: StatsFilter,
    /// Games per queue + known patches for the dropdowns.
    games: Option<Rc<GamesSummary>>,
    /// Which data dropdown (Chế độ / Patch / Số ngày / Rank) is open.
    data_menu: Option<comps::data_filter_row::DataMenu>,
    /// Width of the list area as painted last frame (one-line vs two-line rows).
    area_width: Rc<Cell<f32>>,
    /// The "Sắp xếp" dropdown shows its choices.
    sort_open: bool,
    /// The "Bộ lọc" panel (play style / difficulty / unlock / components) is open.
    filters_open: bool,
    /// "Tình huống": also list rarely picked comps.
    show_situational: bool,
    /// Hub quick filters (play style, difficulty, unlock, components, unit/trait/item seeds).
    quick: CompQuickFilter,
    /// Suggestions under the search box (`comps/search_suggestion.rs`).
    search_dd: comps::search_suggestion::SearchDropdown,
    /// Open tab of the "Bộ lọc" panel, its search box and normalized text.
    filter_tab: Section,
    filter_search: Entity<InputState>,
    filter_query: String,
    _filter_subscription: Subscription,
    /// Items and augments each comp can be filtered by, keyed by comp id.
    facts: HashMap<String, CompFacts>,
    augment_mentions: AugmentMentions,
    /// Bumped whenever `facts` change; the search / panel index is rebuilt when it differs.
    facts_revision: u64,
    /// The background detail prefetch is running.
    prefetching: bool,
    /// Pre-normalized searchable text per `snapshot.comps` entry.
    search_index: Vec<SearchKey>,
    /// Sorted units / traits per `snapshot.comps` entry (render only builds elements).
    row_layouts: Vec<comps::comp_row_units::RowLayout>,
    /// Comp whose share code was just copied from its row (check-mark feedback).
    copied_comp: Option<String>,
    /// Comp whose details are being loaded for a row icon (copy code / import), and which one.
    importing_comp: Option<(String, comps::comp_row_board_actions::BoardAction)>,
    /// Bumped per row-icon click; an answer of an older click is dropped.
    board_action_token: u64,
    /// Indices into `snapshot.comps`: filtered + sorted.
    view: Vec<usize>,
    /// Loaded details by comp id (in memory for the session; the disk cache covers restarts).
    details: HashMap<String, Rc<CompDetails>>,
    detail_state: HashMap<String, DetailState>,
    request_id: u64,
    /// Answers to requests up to this id are dropped (set when the season/patch changes).
    stale_before_request: u64,
    /// Bumped per background prefetch run; an older run stops when it sees a newer one.
    prefetch_generation: u64,
    /// `TFT_COMPS_QUERY` dev aid applied (once).
    dev_query_done: bool,
    /// "<set>|<patch>|<queue id>" the loaded details belong to.
    details_key: String,
    list_scroll: ScrollHandle,
    /// Set by `focus_comp` (no window there): the search box is emptied on the next render.
    clear_search: bool,
    /// Moves keyboard focus to the search box on the next render (needs a window).
    focus_search_pending: bool,
    _subscription: Subscription,
}

impl CompsScreen {
    pub fn new(builder: Entity<BuilderScreen>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Saved teams change in the builder (save / delete / AI chat): redraw the count + list.
        let builder_observer = cx.observe(&builder, |_, _, cx| cx.notify());
        let search = new_search_input("Tìm đội hình, tướng, tộc/hệ, trang bị, lõi…", window, cx);
        let filter_search = new_search_input("Tìm trong bộ lọc…", window, cx);
        // Redraw on typing; the render reads the text.
        let filter_subscription = cx.subscribe(&filter_search, |_, _, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                cx.notify();
            }
        });
        let subscription = cx.subscribe(&search, |this, search, event: &InputEvent, cx| match event {
            InputEvent::Change => {
                this.query = normalize(&search.read(cx).value());
                this.rebuild_view();
                this.select_top_match(cx);
                cx.notify();
            }
            // Enter / Shift+Enter opens the selected comp's "Triển khai" modal.
            // (With the suggestion dropdown showing, Enter is captured earlier, see `render_search`.)
            InputEvent::PressEnter { .. } => this.open_selected(cx),
            _ => {}
        });
        Self {
            // Dev aid (screenshots): TFT_COMPS_TAB=mine opens "Đội hình của tôi".
            tab: if std::env::var("TFT_COMPS_TAB").is_ok_and(|v| v == "mine") { CompsTab::Mine } else { CompsTab::default() },
            builder,
            _builder_observer: builder_observer,
            snapshot: None,
            search,
            query: String::new(),
            selected: None,
            sort: SortKey::AvgPlace,
            sort_reversed: false,
            data_filter: StatsFilter::default(),
            games: None,
            data_menu: None,
            area_width: Rc::new(Cell::new(0.)),
            sort_open: false,
            filters_open: false,
            show_situational: false,
            quick: CompQuickFilter::default(),
            search_dd: Default::default(),
            filter_tab: comps::quick_filter_picker::tab_from_dev_env(),
            filter_search,
            filter_query: String::new(),
            _filter_subscription: filter_subscription,
            facts: HashMap::new(),
            augment_mentions: AugmentMentions::default(),
            facts_revision: 0,
            prefetching: false,
            search_index: Vec::new(),
            row_layouts: Vec::new(),
            copied_comp: None,
            importing_comp: None,
            board_action_token: 0,
            view: Vec::new(),
            details: HashMap::new(),
            detail_state: HashMap::new(),
            request_id: 0,
            stale_before_request: 0,
            prefetch_generation: 0,
            dev_query_done: false,
            details_key: String::new(),
            list_scroll: ScrollHandle::new(),
            clear_search: false,
            focus_search_pending: false,
            _subscription: subscription,
        }
    }

    pub fn set_snapshot(&mut self, snapshot: Rc<MetaSnapshot>, cx: &mut Context<Self>) {
        // The queue is part of the key: comp ids are cluster numbers of one queue's clustering, so
        // the same id may be another comp in Ranked and in Double Up.
        let key = format!("{}|{}|{}", snapshot.set_name, snapshot.patch, snapshot.filter.queue.id());
        if key != self.details_key {
            // New patch / season / queue: old details no longer describe these comps.
            self.details.clear();
            self.detail_state.clear();
            self.stale_before_request = self.request_id;
            self.details_key = key;
        }
        self.search_index = snapshot.comps.iter().map(|c| search_key(&snapshot, c)).collect();
        self.row_layouts = snapshot.comps.iter().map(|c| comps::comp_row_units::row_layout(&snapshot, c)).collect();
        let first_snapshot = self.snapshot.is_none();
        // Dev filter only when asked for: it must not overwrite a cross-link filter set before the first snapshot.
        if first_snapshot && std::env::var_os("TFT_COMPS_FILTER").is_some() {
            self.quick = comps::quick_filter_state::dev_filter_from_env();
        }
        self.rebuild_facts(&snapshot);
        self.snapshot = Some(snapshot);
        self.rebuild_view();
        let exists = |id: &String| self.snapshot.as_ref().is_some_and(|s| s.comps.iter().any(|c| &c.id == id));
        if self.selected.as_ref().is_none_or(|id| !exists(id)) {
            self.selected = self.view.first().and_then(|&i| self.snapshot.as_ref().map(|s| s.comps[i].id.clone()));
        }
        // Dev aid (screenshots): TFT_COMPS_MENU=queue|patch|days|rank opens that data dropdown.
        // Warm every comp's detail (augment filter, search; the disk cache makes the modal instant).
        self.prefetch_details(cx);
        if first_snapshot {
            self.data_menu = std::env::var("TFT_COMPS_MENU").ok().and_then(|v| comps::data_filter_row::DataMenu::from_key(&v));
            self.download_rank_emblems(cx);
        }
        // Dev aid (screenshots): TFT_COMPS_FILTER_OPEN=1 opens the "Bộ lọc" panel.
        if first_snapshot && std::env::var("TFT_COMPS_FILTER_OPEN").is_ok_and(|v| v == "1") {
            self.filters_open = true;
        }
        cx.notify();
    }

    /// "Xem trên trang Đội hình": show this comp in the list (clear filters hiding it, select it, scroll to it).
    pub fn focus_comp(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(snapshot) = self.snapshot.clone() else { return };
        let Some(comp) = snapshot.comps.iter().find(|c| c.id == id) else { return };
        self.tab = CompsTab::Meta;
        // Drop everything that could hide it: the search text and the "Tình huống" filter.
        self.query.clear();
        self.clear_search = true;
        // Keep the user's quick filter when the target already passes it (e.g. a counter clicked in "Khắc chế").
        if !self.quick.is_empty() && !self.passes_quick(&snapshot, comp) {
            self.quick = CompQuickFilter::default();
        }
        if comp.situational {
            self.show_situational = true;
        }
        self.rebuild_view();
        self.select_and_reveal(comp.id.clone(), cx);
    }

    /// Called when the page is opened (sidebar, Ctrl+1..8, "/"): focus + select-all the page's
    /// search box so typing starts a lookup immediately.
    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_search_now(window, cx);
        cx.notify();
    }

    /// Focus the search box (so Esc / Up / Down / Enter reach the list) without selecting its text.
    pub(crate) fn focus_search_quiet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let handle = self.search.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
    }

    fn focus_search_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let handle = self.search.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        self.search.update(cx, |input, cx| input.select_all(window, cx));
    }
}
