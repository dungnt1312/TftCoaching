//! "Khám phá" page: MetaTFT-Explorer-like stats for any combination of units (star, item count),
//! items (optionally on a unit), traits (tier range), each wanted or excluded, and player level,
//! over the global rank / days filter. Filter card, overall numbers, then one full-width table per
//! tab, all in a single scrolling page (see `explorer/mod.rs`). Filter sets can be saved and
//! reloaded. Requests are debounced, run on the background executor and stale responses are dropped
//! (`explorer/explorer_actions.rs`).

#[path = "explorer/mod.rs"]
mod explorer;

use gpui_kit::component::scroll::ScrollableElement as _;
use crate::comp_view_parts::new_search_input;
use crate::design_tokens::{text_size, tokens};
use crate::ui::ui_badges::Tone;
use crate::ui::ui_button::{ButtonSize, ButtonVariant, ui_button};
use crate::ui::ui_feedback::ui_feedback;
use crate::ui::ui_table_sort::{SortableTables, TableSorts};
use explorer::ExplorerView;
use explorer::explorer_dev_query::query_from_env;
use explorer::explorer_filter_search::FilterSearch;
use explorer::explorer_tabs::{DEFAULT_MIN_GAMES, ExplorerTab};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::v_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::rc::Rc;
use std::time::Duration;
use tft_core::explorer_bookmarks_store::ExplorerBookmarks;
use tft_core::meta_snapshot::{ItemKind, MetaSnapshot};
use tft_core::meta_stats_filter::StatsFilter;
use tft_core::metatft_explorer_client::ExplorerOptions;
use tft_core::metatft_explorer_query::ExplorerQuery;
use tft_core::text_search::normalize;

pub struct ExplorerScreen {
    snapshot: Option<Rc<MetaSnapshot>>,
    /// Rank / days filter the shown result was loaded for (follows `snapshot.filter`).
    filter: Option<StatsFilter>,
    /// Filter of the last fetch; differs from `filter` until the page is rendered (shown), so
    /// nothing is requested at app start or while another page is open.
    fetched_filter: Option<StatsFilter>,
    query: ExplorerQuery,
    /// Board size of the comps tab + the split of the last opened split tab.
    options: ExplorerOptions,
    /// Last good result (kept on screen, dimmed, while the next one loads).
    view: Option<Rc<ExplorerView>>,
    loading: bool,
    error: Option<String>,
    /// Bumped per request; a response with an older id is dropped.
    request_id: u64,
    /// Pending debounce + fetch; replacing it cancels the older one.
    fetch_task: Option<Task<()>>,
    /// Filter search box: its input, entries and dropdown.
    filter_search: FilterSearch,
    search: Entity<InputState>,
    tab: ExplorerTab,
    /// Tool row of the table: name search, minimum games, costs, item kind, placement.
    table_search: Entity<InputState>,
    table_query: String,
    /// Empty `table_search` at the next render (needs the window).
    clear_table_search: bool,
    min_games: Entity<InputState>,
    min_games_value: u64,
    costs: Vec<u8>,
    item_kind: Option<ItemKind>,
    placement: Option<u8>,
    /// Rows drawn so far ("Hiện thêm" adds a page).
    shown_rows: usize,
    /// Saved + recent filter sets (`explorer-bookmarks.json`) and their panel.
    bookmarks: ExplorerBookmarks,
    bookmarks_open: bool,
    bookmark_name: Entity<InputState>,
    /// Outcome of the last save / delete.
    bookmark_notice: Option<SharedString>,
    /// Column order the user picked per table.
    sorts: TableSorts,
    _subscriptions: [Subscription; 4],
}

impl SortableTables for ExplorerScreen {
    fn table_sorts(&self) -> &TableSorts {
        &self.sorts
    }
    fn table_sorts_mut(&mut self) -> &mut TableSorts {
        &mut self.sorts
    }
}

impl ExplorerScreen {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = new_search_input("Tìm tướng, tộc hệ, trang bị hoặc cấp để thêm điều kiện", window, cx);
        let on_search = cx.subscribe_in(&search, window, |this, search, event: &InputEvent, window, cx| match event {
            InputEvent::Change => {
                this.filter_search.query = normalize(&search.read(cx).value());
                this.filter_search.open = !this.filter_search.query.is_empty();
                cx.notify();
            }
            InputEvent::PressEnter { .. } if this.filter_search.open && !this.filter_search.query.is_empty() => {
                let first = this.snapshot.as_ref().and_then(|s| this.filter_search.matches(s).into_iter().next());
                if let Some(cand) = first {
                    this.pick(cand.pick, window, cx);
                }
            }
            _ => {}
        });
        let table_search = new_search_input("Tìm trong bảng", window, cx);
        let on_table_search = cx.subscribe(&table_search, |this, input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.table_query = normalize(&input.read(cx).value());
                this.table_changed(cx);
            }
        });
        let min_games = cx.new(|cx| InputState::new(window, cx).default_value(DEFAULT_MIN_GAMES.to_string()));
        let on_min_games = cx.subscribe(&min_games, |this, input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                // Blank or not a number = no minimum.
                this.min_games_value = input.read(cx).value().trim().parse().unwrap_or(0);
                this.table_changed(cx);
            }
        });
        let bookmark_name = new_search_input("Tên bộ lọc (có thể bỏ trống)", window, cx);
        let save_on_enter = cx.subscribe_in(&bookmark_name, window, |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.save_bookmark(window, cx);
            }
        });
        Self {
            snapshot: None,
            filter: None,
            fetched_filter: None,
            query: ExplorerQuery::default(),
            options: ExplorerOptions::default(),
            view: None,
            loading: false,
            error: None,
            request_id: 0,
            fetch_task: None,
            filter_search: FilterSearch::default(),
            search,
            tab: ExplorerTab::default(),
            table_search,
            table_query: String::new(),
            clear_table_search: false,
            min_games,
            min_games_value: DEFAULT_MIN_GAMES,
            costs: Vec::new(),
            item_kind: None,
            placement: None,
            shown_rows: ExplorerTab::default().page_rows(),
            bookmarks: ExplorerBookmarks::load(),
            sorts: TableSorts::default(),
            bookmarks_open: false,
            bookmark_name,
            bookmark_notice: None,
            _subscriptions: [on_search, on_table_search, on_min_games, save_on_enter],
        }
    }

    pub fn set_snapshot(&mut self, snapshot: Rc<MetaSnapshot>, cx: &mut Context<Self>) {
        let first = self.snapshot.is_none();
        if first {
            self.query = query_from_env(&snapshot);
            // Dev aids (screenshots), see `explorer_dev_query`.
            if let Some(tab) = std::env::var("TFT_EXPLORER_TAB").ok().and_then(|k| ExplorerTab::from_key(&k)) {
                self.tab = tab;
                self.shown_rows = tab.page_rows();
                self.options.split = tab.split().unwrap_or(self.options.split);
            }
            let panel = std::env::var("TFT_EXPLORER_PICKER").unwrap_or_default();
            self.filter_search.open = panel == "search";
            self.bookmarks_open = panel == "bookmarks";
        }
        self.filter_search.set_snapshot(&snapshot);
        let filter = snapshot.filter.clone();
        self.snapshot = Some(snapshot);
        // Fetching is deferred to the first render after a filter change (see `render`).
        self.filter = Some(filter);
        cx.notify();
    }

    /// Page opened (sidebar, Ctrl+N, "/"): ready to type a condition.
    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.read(cx).focus_handle(cx).focus(window, cx);
    }

    fn render_header(&self, snapshot: &MetaSnapshot, cx: &App) -> Div {
        let tk = tokens(cx);
        let f = snapshot.filter.clone();
        // The "Khám phá" group draws the page title; this line names the data the numbers use.
        gpui_kit::component::h_flex()
            .flex_none()
            .gap(px(10.))
            .items_center()
            .child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(format!("Dữ liệu: {} · {} ngày · bản {}", f.rank.label(), f.days, snapshot.patch)))
            .when(self.loading, |d| d.child(div().text_size(px(text_size::caption())).text_color(tk.accent_text).child("Đang tải...")))
    }

    fn render_body(&self, snapshot: &MetaSnapshot, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        if let Some(error) = &self.error {
            let retry = ui_button("ex-retry", ButtonVariant::Primary, ButtonSize::Sm, false, false, cx)
                .child(crate::ui::ui_button::button_icon("refresh", 13.)).child("Thử lại")
                .on_click(cx.listener(|this, _, _, cx| this.fetch(Duration::ZERO, cx)))
                .into_any_element();
            return v_flex().child(ui_feedback(Tone::Danger, Some("Không tải được thống kê".into()), error.clone(), Some(retry), cx));
        }
        let Some(view) = self.view.clone() else {
            return v_flex().p(px(24.)).text_color(tk.text_secondary).child("Đang tải thống kê từ MetaTFT...");
        };
        let table = match self.tab {
            ExplorerTab::Games => self.render_games_tab(snapshot, &view, cx),
            _ => self.render_table(snapshot, &view.result, cx),
        };
        v_flex()
            .gap(px(12.))
            .when(self.loading, |d| d.opacity(0.55))
            .child(self.render_result_header(snapshot, &view.result, cx))
            .child(v_flex().child(self.render_tab_strip(cx)).child(self.render_tool_row(cx)).child(table))
    }
}

impl Render for ExplorerScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let Some(snapshot) = self.snapshot.clone() else {
            return div().p(px(24.)).text_color(tk.text_secondary).child("Đang tải dữ liệu...").into_any_element();
        };
        if std::mem::take(&mut self.clear_table_search) {
            self.table_search.update(cx, |input, cx| input.set_value("", window, cx));
        }
        // Page is visible: load once per rank/days filter (lazy, like the leaderboard).
        if self.filter.is_some() && self.filter != self.fetched_filter {
            self.fetched_filter = self.filter.clone();
            self.fetch(Duration::ZERO, cx);
        }
        v_flex()
            .size_full()
            .min_h_0()
            .gap(px(10.))
            .child(self.render_header(&snapshot, cx))
            .child(
                v_flex()
                    .id("explorer-body")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .gap(px(14.))
                    .pr(px(crate::ui::ui_layout::SCROLL_GUTTER))
                    .pb(px(12.))
                    .child(self.render_filter_panel(&snapshot, cx))
                    .child(self.render_body(&snapshot, cx)),
            )
            .into_any_element()
    }
}
