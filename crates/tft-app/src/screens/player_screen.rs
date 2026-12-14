//! "Lịch sử đấu" page (nav key `player`): look up a Riot ID on a region and show it the way
//! MetaTFT's player page does — queue tabs on top, a row with the profile card (rank emblem, ladder
//! position, summary, player tags) and the top card (20 latest matches: spread, stats, playstyle |
//! LP chart), then across the whole page three tabs: "Trận Gần Đây" (matches; each opens a lobby +
//! post-game analysis, searchable by champion / item / trait), "Thống Kê" (stats, most played) and
//! "Insight".
//! The fetch is blocking, so it runs on the background executor; rendering only reads the cached
//! `PlayerProfile` + the insights of the current filter (recomputed when the filter changes).
//! Layout lives in `player/player_page_layout.rs`, data actions in `player/player_lookup_actions.rs`.

#[path = "player/mod.rs"]
mod player;

use gpui_kit::component::scroll::ScrollableElement as _;
use crate::comp_view_parts::new_search_input;
use crate::ui::ui_table_sort::{SortableTables, TableSorts};
use crate::design_tokens::tokens;
use crate::ui::ui_badges::Tone;
use crate::ui::ui_feedback::ui_feedback;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::v_flex;
use gpui_kit::*;
use player::player_follow_list::FollowState;
use player::player_match_actions::CopyKind;
use player::player_search_history_actions::HistoryDropdown;
use player::player_lp_trend_card::LpWindow;
use player::player_match_detail_panel::{DetailState, DetailTab};
use player::player_match_timeline_state::TimelineView;
use player::player_view_cache::PlayerViewCache;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use tft_core::match_analysis::MatchAnalysis;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::player_history_insights::HistoryInsights;
use tft_core::player_profile::{PlayerProfile, load_last_search};
use tft_core::player_profile_insights::{PlayerInsights, QueueFilter};
use tft_core::text_search::normalize;


const REGIONS: [&str; 13] = ["VN2", "KR", "JP1", "NA1", "EUW1", "EUN1", "SG2", "TW2", "OC1", "BR1", "LA1", "TR1", "ME1"];
/// Matches added to the history per "Xem thêm".
const PAGE: usize = 20;

/// How many latest matches the stats look at.
#[derive(Clone, Copy, PartialEq, Eq)]
enum MatchWindow {
    Last20,
    Last50,
    Season,
}

impl MatchWindow {
    const ALL: [MatchWindow; 3] = [MatchWindow::Last20, MatchWindow::Last50, MatchWindow::Season];

    fn limit(self) -> Option<usize> {
        match self {
            MatchWindow::Last20 => Some(20),
            MatchWindow::Last50 => Some(50),
            MatchWindow::Season => None,
        }
    }

    fn label(self) -> &'static str {
        match self {
            MatchWindow::Last20 => "20 trận",
            MatchWindow::Last50 => "50 trận",
            MatchWindow::Season => "Cả mùa",
        }
    }
}

/// Sections of a looked-up player (tab bar under the profile cards).
#[derive(Clone, Copy, PartialEq, Eq)]
enum PlayerTab {
    History,
    Overview,
    Insights,
}

const TABS: [(PlayerTab, &str); 3] = [(PlayerTab::History, "Trận Gần Đây"), (PlayerTab::Overview, "Thống Kê"), (PlayerTab::Insights, "Insight")];

const QUEUES: [(QueueFilter, &str); 3] = [(QueueFilter::All, "Tất cả"), (QueueFilter::Ranked, "Xếp hạng"), (QueueFilter::Normal, "Thường")];

enum LookupState {
    Idle,
    Loading,
    Error(String),
    /// Profile + aggregates of the current filter (overview numbers, history insights).
    Result(Rc<PlayerProfile>, Rc<PlayerInsights>, Rc<HistoryInsights>),
}

pub struct PlayerScreen {
    snapshot: Option<Rc<MetaSnapshot>>,
    region: &'static str,
    input: Entity<InputState>,
    state: LookupState,
    queue: QueueFilter,
    window: MatchWindow,
    /// Matches currently listed in the history (grows by `PAGE`).
    shown: usize,
    tab: PlayerTab,
    /// Window of the LP chart.
    lp_window: LpWindow,
    /// "Lịch Sử ĐNG" lists every set (else the first three).
    show_all_seasons: bool,
    /// Column order the user picked per table.
    sorts: TableSorts,
    /// Width of the result area, measured each frame (`width_tracker`).
    page_width: Rc<std::cell::Cell<f32>>,
    /// Search box over the match list (unit / item / trait names) + its normalized text.
    match_search: Entity<InputState>,
    match_query: String,
    /// Play-style tags + filtered match list, recomputed only when profile / filters change.
    view_cache: RefCell<PlayerViewCache>,
    /// Match id whose lobby / analysis panel is open.
    expanded: Option<String>,
    /// Focused while the match modal is open, so Esc reaches this page wherever focus was.
    pub(crate) modal_focus: FocusHandle,
    /// Loaded lobbies by match id (kept while the page lives; also cached on disk).
    details: HashMap<String, DetailState>,
    /// Analysis of the looked-up player per loaded match (cleared on new search / snapshot).
    analyses: HashMap<String, Option<Rc<MatchAnalysis>>>,
    detail_tab: DetailTab,
    /// Round-by-round recordings of opened matches + what their tabs show.
    pub(crate) timeline: TimelineView,
    /// Last search remembered from a previous run, searched once when the snapshot first arrives.
    pending_autoload: bool,
    /// Bumped per search so a slow older response cannot overwrite a newer one.
    request_id: u64,
    /// Followed players + their latest summaries ("Đang theo dõi" strip).
    follow: FollowState,
    /// Search box dropdown (history / followed / suggestions).
    history: HistoryDropdown,
    /// Copy button just used: (match key, which) — shows "Đã sao chép" for ~2 s.
    copied: Option<(String, CopyKind)>,
    _subscriptions: Vec<Subscription>,
}

impl SortableTables for PlayerScreen {
    fn table_sorts(&self) -> &TableSorts {
        &self.sorts
    }
    fn table_sorts_mut(&mut self) -> &mut TableSorts {
        &mut self.sorts
    }
}

impl PlayerScreen {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Tìm kiếm Tên Hiển Thị #Thẻ Tên"));
        let subscription = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| this.on_search_input_event(event, window, cx));
        let match_search = new_search_input("Tìm theo tướng, trang bị, tộc/hệ...", window, cx);
        let search_subscription = cx.subscribe(&match_search, |this, search, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.match_query = normalize(&search.read(cx).value());
                this.shown = PAGE;
                cx.notify();
            }
        });
        let mut region = REGIONS[0];
        let mut pending_autoload = false;
        if let Some((saved_region, riot_id)) = load_last_search() {
            region = REGIONS.iter().copied().find(|r| r.eq_ignore_ascii_case(&saved_region)).unwrap_or(region);
            input.update(cx, |state, cx| state.set_value(riot_id, window, cx));
            pending_autoload = true;
        }
        Self {
            snapshot: None,
            region,
            input,
            state: LookupState::Idle,
            queue: QueueFilter::All,
            window: MatchWindow::Last20,
            shown: PAGE,
            // Dev aid for off-screen screenshots: `TFT_PLAYER_TAB=history|insights`.
            tab: match std::env::var("TFT_PLAYER_TAB").as_deref() {
                Ok("overview" | "stats") => PlayerTab::Overview,
                Ok("insights") => PlayerTab::Insights,
                _ => PlayerTab::History,
            },
            lp_window: LpWindow::Last100,
            show_all_seasons: false,
            sorts: TableSorts::default(),
            page_width: Rc::new(std::cell::Cell::new(1000.)),
            match_search,
            match_query: String::new(),
            view_cache: RefCell::default(),
            expanded: None,
            modal_focus: cx.focus_handle(),
            details: HashMap::new(),
            analyses: HashMap::new(),
            // MetaTFT opens a match on its players list.
            detail_tab: DetailTab::Lobby,
            timeline: TimelineView::default(),
            pending_autoload,
            request_id: 0,
            follow: FollowState::load(),
            history: HistoryDropdown::default(),
            copied: None,
            _subscriptions: vec![subscription, search_subscription],
        }
    }

    pub fn set_snapshot(&mut self, snapshot: Rc<MetaSnapshot>, cx: &mut Context<Self>) {
        self.snapshot = Some(snapshot);
        // Comp indices of cached aggregates / analyses belong to the old snapshot: recompute.
        self.recompute_aggregates();
        self.analyses.clear();
        if let Some(open) = self.expanded.clone() {
            self.ensure_analysis(&open);
        }
        // Dev aid: `TFT_PLAYER_SHOW_HISTORY` with nothing to auto-load opens the empty-box dropdown.
        if !self.pending_autoload && std::env::var_os("TFT_PLAYER_SHOW_HISTORY").is_some() {
            self.open_history(cx);
        }
        if std::mem::take(&mut self.pending_autoload) {
            // Auto-load of the remembered player: reuse the cached profile if recent.
            self.search(false, cx);
        }
        cx.notify();
    }

    /// (puuid, Riot ID) of the looked-up player, to find them in a match lobby.
    pub(crate) fn profile_identity(&self) -> Option<(String, String)> {
        match &self.state {
            LookupState::Result(profile, ..) => Some((profile.puuid.clone(), profile.riot_id.clone())),
            _ => None,
        }
    }

    /// Looks up another player (a lobby name) on the match's server (`platform`, e.g. "VN2").
    pub(crate) fn open_player(&mut self, riot_id: &str, platform: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(region) = Self::known_region(platform) {
            self.region = region;
        }
        let riot_id = riot_id.to_string();
        // Setting the box by code must not reopen the dropdown through its `Change` event.
        self.history.quiet_value = Some(riot_id.clone());
        self.history.open = false;
        self.input.update(cx, |state, cx| state.set_value(riot_id, window, cx));
        // A leftover match filter would hide the new player's games ("Không có trận nào").
        self.match_query.clear();
        self.match_search.update(cx, |state, cx| state.set_value("", window, cx));
        self.tab = PlayerTab::History;
        self.search(true, cx);
    }
}

impl Render for PlayerScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let Some(snapshot) = self.snapshot.clone() else {
            return div().p(px(24.)).text_color(tk.text_secondary).child("Đang tải dữ liệu...").into_any_element();
        };
        // An open match is a modal over the page (not an expanded row).
        let modal = match &self.state {
            LookupState::Result(profile, ..) => self.render_match_modal(&snapshot, &profile.clone(), cx),
            _ => None,
        };
        // Keyboard into the modal: Esc then closes it even if the click on a row dropped focus.
        if modal.is_some() && !self.modal_focus.contains_focused(window, cx) {
            window.focus(&self.modal_focus, cx);
        }
        let body = match &self.state {
            LookupState::Idle => div()
                .p(px(12.))
                .text_color(tk.text_secondary)
                .child("Chọn khu vực, nhập Riot ID dạng Tên#TAG rồi bấm Tìm Kiếm. Để trống ô rồi bấm Tìm Kiếm để mở tài khoản của bạn.")
                .into_any_element(),
            LookupState::Loading => div().p(px(12.)).text_color(tk.text_secondary).child("Đang tải dữ liệu người chơi...").into_any_element(),
            LookupState::Error(message) => ui_feedback(Tone::Danger, None, message.clone(), None, cx).into_any_element(),
            LookupState::Result(profile, ins, history) => {
                let (profile, ins, history) = (profile.clone(), ins.clone(), history.clone());
                self.render_result(&snapshot, &profile, &ins, &history, cx)
            }
        };
        div()
            .relative()
            .size_full()
            // Esc closes the open match (focus sits in the modal while it is shown).
            .capture_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                if ev.keystroke.key == "escape" && this.expanded.is_some() {
                    this.close_match(window, cx);
                    cx.stop_propagation();
                }
                // ← / → step through the rounds of "Chi tiết vòng" (Alt+← stays "back").
                let arrow = match ev.keystroke.key.as_str() {
                    "left" => Some(false),
                    "right" => Some(true),
                    _ => None,
                };
                if let Some(forward) = arrow.filter(|_| !ev.keystroke.modifiers.modified() && this.modal_focus.contains_focused(window, cx)) {
                    if this.step_round(forward, cx) {
                        cx.stop_propagation();
                    }
                }
            }))
            .child(
                v_flex()
                    .size_full()
                    .min_h_0()
                    .gap(px(14.))
                    .child(self.render_top_bar(cx))
                    .child(
                        div()
                            .id("player-body")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scrollbar()
                            .pr(px(crate::ui::ui_layout::SCROLL_GUTTER))
                            .child(body),
                    ),
            )
            .children(modal)
            .into_any_element()
    }
}

impl PlayerScreen {
    /// Called when the page is opened (sidebar, Ctrl+1..9, "/"): focus + select-all the page's
    /// search box so typing starts a lookup immediately.
    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.input.read(cx).focus_handle(cx).focus(window, cx);
        self.input.update(cx, |input, cx| input.select_all(window, cx));
        cx.notify();
    }
}
