//! "Khám phá" page: MetaTFT-Explorer-like stats for any combination of units (star, item count),
//! items (optionally on a unit), traits (tier range), each wanted or excluded, and player level,
//! over the global rank / days filter. Filter sets can be saved and reloaded. Headline numbers + the breakdown tables ("add one more thing") + the comps / boards the
//! combination appears in. Requests are debounced, run on the background executor and stale
//! responses are dropped (`explorer/explorer_actions.rs`).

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
use explorer::explorer_picker::{PickerKind, PickerState};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::v_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::rc::Rc;
use std::time::Duration;
use tft_core::explorer_bookmarks_store::ExplorerBookmarks;
use tft_core::meta_snapshot::MetaSnapshot;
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
    /// Board size of "Đội hình đầy đủ" + the picked "Phân tích thêm" split.
    options: ExplorerOptions,
    /// Last good result (kept on screen, dimmed, while the next one loads).
    view: Option<Rc<ExplorerView>>,
    loading: bool,
    error: Option<String>,
    /// Bumped per request; a response with an older id is dropped.
    request_id: u64,
    /// Pending debounce + fetch; replacing it cancels the older one.
    fetch_task: Option<Task<()>>,
    picker: Option<PickerState>,
    search: Entity<InputState>,
    /// Saved + recent filter sets (`explorer-bookmarks.json`) and their panel.
    bookmarks: ExplorerBookmarks,
    bookmarks_open: bool,
    bookmark_name: Entity<InputState>,
    /// Outcome of the last save / delete.
    bookmark_notice: Option<SharedString>,
    /// Column order the user picked per table.
    sorts: TableSorts,
    _subscriptions: [Subscription; 2],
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
        let search = new_search_input("Tìm theo tên...", window, cx);
        let subscription = cx.subscribe(&search, |this, search, event: &InputEvent, cx| match event {
            InputEvent::Change => {
                let text = normalize(&search.read(cx).value());
                if let Some(p) = &mut this.picker {
                    p.query = text;
                }
                cx.notify();
            }
            InputEvent::PressEnter { .. } => {
                if let Some(id) = this.picker.as_ref().and_then(|p| p.first_match()) {
                    this.pick(&id, cx);
                }
            }
            _ => {}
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
            picker: None,
            search,
            bookmarks: ExplorerBookmarks::load(),
            sorts: TableSorts::default(),
            bookmarks_open: false,
            bookmark_name,
            bookmark_notice: None,
            _subscriptions: [subscription, save_on_enter],
        }
    }

    pub fn set_snapshot(&mut self, snapshot: Rc<MetaSnapshot>, cx: &mut Context<Self>) {
        let first = self.snapshot.is_none();
        if first {
            self.query = query_from_env(&snapshot);
            // Dev aid (screenshots): `TFT_EXPLORER_SPLIT=extra_traits|level|server|rank`.
            if let Some(split) = std::env::var("TFT_EXPLORER_SPLIT").ok().and_then(|k| tft_core::metatft_explorer_splits::SplitKind::from_key(&k)) {
                self.options.split = split;
            }
        }
        let filter = snapshot.filter.clone();
        self.snapshot = Some(snapshot.clone());
        if first {
            self.picker = match std::env::var("TFT_EXPLORER_PICKER").as_deref() {
                Ok("unit") => Some(PickerKind::Unit),
                Ok("item") => Some(PickerKind::Item),
                Ok("trait") => Some(PickerKind::Trait),
                Ok("level") => Some(PickerKind::Level),
                _ => None,
            }
            .map(|kind| PickerState::new(kind, &snapshot, self.query.main_unit()));
            self.bookmarks_open = std::env::var("TFT_EXPLORER_PICKER").as_deref() == Ok("bookmarks");
        }
        // Fetching is deferred to the first render after a filter change (see `render`).
        self.filter = Some(filter);
        cx.notify();
    }

    /// Page opened (sidebar, Ctrl+N, "/"): start adding a unit.
    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_picker(PickerKind::Unit, window, cx);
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
        v_flex()
            .gap(px(12.))
            .when(self.loading, |d| d.opacity(0.55))
            .child(self.render_result_header(&view.result, cx))
            .child(self.render_boards(snapshot, &view, cx))
            .child(self.render_tables(snapshot, &view.result, cx))
            .child(
                gpui_kit::component::h_flex()
                    .items_start()
                    .flex_wrap()
                    .gap(px(12.))
                    .children(self.render_builds_table(snapshot, &view.result, cx))
                    .child(self.render_exact_comps_table(snapshot, &view.result, cx))
                    .child(self.render_splits_table(snapshot, &view.result, cx)),
            )
    }
}

impl Render for ExplorerScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let Some(snapshot) = self.snapshot.clone() else {
            return div().p(px(24.)).text_color(tk.text_secondary).child("Đang tải dữ liệu...").into_any_element();
        };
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
            .child(self.render_query_bar(&snapshot, cx))
            .children(self.render_picker(&snapshot, cx))
            .children(self.render_bookmarks_panel(&snapshot, cx))
            .child(v_flex().id("explorer-body").flex_1().min_h_0().overflow_y_scrollbar().pr(px(crate::ui::ui_layout::SCROLL_GUTTER)).pb(px(12.)).child(self.render_body(&snapshot, cx)))
            .into_any_element()
    }
}
