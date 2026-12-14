//! "Bảng xếp hạng" page: the top-1000 ranked ladder of one server (MetaTFT leaderboard) with
//! region chips, the server's Challenger / Grandmaster LP cut-offs, an accent-insensitive name search
//! and a virtualized table; the "Tuyển thủ" chip lists known pro players of every server instead.
//! Clicking a row opens that player on "Người chơi".
//! Data: `tft_core::metatft_leaderboard_client` (disk-cached 15 min).

#[path = "leaderboard/leaderboard_cutoffs_bar.rs"]
mod leaderboard_cutoffs_bar;
#[path = "leaderboard/leaderboard_row_view.rs"]
mod leaderboard_row_view;
#[path = "leaderboard/leaderboard_rank_style.rs"]
mod leaderboard_rank_style;

use crate::app_navigation::{NavTarget, navigate};
use crate::comp_view_parts::{new_search_input, no_results, search_box};
use crate::design_tokens::tokens;
use crate::ui::ui_badges::Tone;
use crate::ui::ui_button::{ButtonSize, ButtonVariant, ui_button};
use crate::ui::ui_feedback::ui_feedback;
use crate::ui::ui_table_sort::{SortableTables, TableSorts};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::*;
use leaderboard_row_view::{TABLE, header_row, ladder_row, sort_value};
use std::ops::Range;
use std::rc::Rc;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::metatft_leaderboard_client::{LadderEntry, PRO_LADDER, RankCutoffs, fetch_cutoffs, fetch_ladder};
use tft_core::rank_emblem_cache::{EmblemSize, download_emblems, emblem_file, tier_from_rank_text};
use tft_core::text_search::{SearchKey, normalize};

/// Same servers as the "Người chơi" page (its list is private to that screen).
const REGIONS: [&str; 13] = ["VN2", "KR", "JP1", "NA1", "EUW1", "EUN1", "SG2", "TW2", "OC1", "BR1", "LA1", "TR1", "ME1"];

enum LadderState {
    Idle,
    Loading,
    Ready(Rc<Vec<LadderEntry>>),
    Error(String),
}

pub struct LeaderboardScreen {
    state: LadderState,
    /// One of `REGIONS`, or `PRO_LADDER`.
    region: &'static str,
    /// LP cut-offs of `region` (`None` while loading, when unavailable and on the pro ladder).
    cutoffs: Option<RankCutoffs>,
    search: Entity<InputState>,
    /// Normalized query (empty = everyone).
    query: String,
    /// Searchable text per entry (same order as the entries), built once per download.
    keys: Vec<SearchKey>,
    /// Indices of the entries matching `query`, in table order (by rank unless a column is picked).
    visible: Vec<usize>,
    scroll: UniformListScrollHandle,
    /// Column order the user picked per table.
    sorts: TableSorts,
    /// Bumped per request so a slow response of a previous region cannot overwrite a newer one.
    request_id: u64,
    _subscription: Subscription,
}

impl SortableTables for LeaderboardScreen {
    fn table_sorts(&self) -> &TableSorts {
        &self.sorts
    }
    fn table_sorts_mut(&mut self) -> &mut TableSorts {
        &mut self.sorts
    }
    fn table_sort_changed(&mut self) {
        self.refilter();
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
    }
}

impl LeaderboardScreen {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = new_search_input("Tìm người chơi...", window, cx);
        let subscription = cx.subscribe(&search, |this, search, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.query = normalize(&search.read(cx).value());
                this.refilter();
                cx.notify();
            }
        });
        Self {
            state: LadderState::Idle,
            region: REGIONS[0],
            cutoffs: None,
            search,
            query: String::new(),
            keys: Vec::new(),
            visible: Vec::new(),
            scroll: UniformListScrollHandle::new(),
            sorts: TableSorts::default(),
            request_id: 0,
            _subscription: subscription,
        }
    }

    /// The ladder does not depend on the meta snapshot.
    pub fn set_snapshot(&mut self, _snapshot: Rc<MetaSnapshot>, _cx: &mut Context<Self>) {}

    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |state, cx| state.focus(window, cx));
    }

    fn refilter(&mut self) {
        self.visible = (0..self.keys.len()).filter(|&i| self.keys[i].matches(&self.query)).collect();
        if let LadderState::Ready(entries) = &self.state {
            let sorted = self.sorts.sorted(TABLE, &self.visible, |&i, col| entries.get(i).map_or(crate::ui::ui_table_sort::SortValue::Missing, |e| sort_value(e, col)));
            self.visible = sorted.into_iter().copied().collect();
        }
    }

    /// Downloads the ladder of the selected region off the UI thread (`force` = "Làm mới").
    fn load(&mut self, force: bool, cx: &mut Context<Self>) {
        self.request_id += 1;
        let request_id = self.request_id;
        let region = self.region;
        self.state = LadderState::Loading;
        self.load_cutoffs(force, cx);
        cx.notify();
        let task = cx.background_spawn(async move { fetch_ladder(region, force) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            this.update(cx, |screen, cx| {
                if screen.request_id != request_id {
                    return;
                }
                screen.state = match result {
                    Ok(entries) => {
                        screen.keys = entries.iter().map(|e| SearchKey::new([e.riot_id.as_str(), e.pro_name.as_str()])).collect();
                        screen.fetch_emblems(&entries, cx);
                        LadderState::Ready(Rc::new(entries))
                    }
                    Err(err) => {
                        screen.keys.clear();
                        LadderState::Error(format!("{err:#}"))
                    }
                };
                screen.refilter();
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Loads the LP cut-offs of the selected server beside the ladder. A failure only hides the bar.
    fn load_cutoffs(&mut self, force: bool, cx: &mut Context<Self>) {
        self.cutoffs = None;
        let (request_id, region) = (self.request_id, self.region);
        if region == PRO_LADDER {
            return;
        }
        let task = cx.background_spawn(async move { fetch_cutoffs(region, force) });
        cx.spawn(async move |this, cx| {
            let cutoffs = task.await.unwrap_or_else(|err| {
                eprintln!("rank cut-offs {region}: {err:#}");
                None
            });
            this.update(cx, |screen, cx| {
                if screen.request_id == request_id {
                    screen.cutoffs = cutoffs;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Downloads the small emblem of every tier on this ladder that is not on disk yet, then repaints.
    fn fetch_emblems(&mut self, entries: &[LadderEntry], cx: &mut Context<Self>) {
        let mut tiers: Vec<&'static str> = entries.iter().filter_map(|e| tier_from_rank_text(&e.rating_text)).collect();
        tiers.sort_unstable();
        tiers.dedup();
        tiers.retain(|t| emblem_file(t, EmblemSize::Small).is_none());
        if tiers.is_empty() {
            return;
        }
        let task = cx.background_spawn(async move { tiers.into_iter().map(download_emblems).sum::<usize>() });
        cx.spawn(async move |this, cx| {
            if task.await > 0 {
                this.update(cx, |_, cx| cx.notify()).ok();
            }
        })
        .detach();
    }

    fn select_region(&mut self, region: &'static str, cx: &mut Context<Self>) {
        if region != self.region {
            self.region = region;
            self.load(false, cx);
        }
    }

    /// Server to look the row's player up on; `None` for a pro on a server the player page lacks.
    fn lookup_region(&self, entry: &LadderEntry) -> Option<&'static str> {
        if self.region == PRO_LADDER { REGIONS.into_iter().find(|r| *r == entry.region) } else { Some(self.region) }
    }

    fn render_top_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let chips = REGIONS.into_iter().chain([PRO_LADDER]).map(|region| {
            let variant = if region == self.region { ButtonVariant::Selected } else { ButtonVariant::Secondary };
            ui_button(SharedString::from(format!("ladder-region-{region}")), variant, ButtonSize::Sm, false, false, cx)
                .child(if region == PRO_LADDER { "Tuyển thủ" } else { region })
                .on_click(cx.listener(move |this, _, _, cx| this.select_region(region, cx)))
        });
        let loading = matches!(self.state, LadderState::Loading);
        h_flex()
            .flex_wrap()
            .gap(px(8.))
            .items_center()
            .child(search_box(&self.search, Some(260.), cx))
            .child(h_flex().flex_wrap().gap(px(4.)).children(chips))
            .child(
                ui_button("ladder-refresh", ButtonVariant::Secondary, ButtonSize::Sm, false, loading, cx)
                    .child(crate::ui::ui_button::button_icon("refresh", 13.)).child("Làm mới")
                    .on_click(cx.listener(|this, _, _, cx| this.load(true, cx))),
            )
    }

    fn render_table(&self, entries: &Rc<Vec<LadderEntry>>, cx: &mut Context<Self>) -> AnyElement {
        if self.visible.is_empty() {
            return no_results("người chơi", &self.search.read(cx).value(), cx).into_any_element();
        }
        let entries = entries.clone();
        let list = uniform_list(
            "ladder-list",
            self.visible.len(),
            cx.processor(move |this, range: Range<usize>, _window, cx| {
                range
                    .filter_map(|pos| {
                        let index = *this.visible.get(pos)?;
                        let entry = entries.get(index)?;
                        let row = ladder_row(entry, index, cx);
                        // Row click → "Người chơi" page, looked up on the player's own server.
                        Some(match this.lookup_region(entry) {
                            Some(region) => {
                                let target = NavTarget::Player { region: region.to_string(), riot_id: entry.riot_id.clone() };
                                row.cursor_pointer().on_click(move |_, _, cx| navigate(target.clone(), cx))
                            }
                            None => row,
                        })
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.scroll)
        .pr(px(crate::ui::ui_layout::SCROLL_GUTTER))
        .size_full();
        // Scrollbar lives on the non-scrolling parent so the thumb stays put while rows scroll.
        let list_area = div().relative().flex_1().min_h_0().child(list).vertical_scrollbar(&self.scroll);
        v_flex().flex_1().min_h_0().child(header_row(self, cx).mr(px(crate::ui::ui_layout::SCROLL_GUTTER))).child(list_area).into_any_element()
    }
}

impl Render for LeaderboardScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if matches!(self.state, LadderState::Idle) {
            self.load(false, cx);
        }
        let tk = tokens(cx);
        let body = match &self.state {
            LadderState::Idle | LadderState::Loading => div().p(px(12.)).text_color(tk.text_secondary).child("Đang tải bảng xếp hạng...").into_any_element(),
            LadderState::Error(message) => ui_feedback(Tone::Danger, Some("Không tải được bảng xếp hạng".into()), message.clone(), None, cx).into_any_element(),
            LadderState::Ready(entries) => {
                let entries = entries.clone();
                self.render_table(&entries, cx)
            }
        };
        let count = match &self.state {
            LadderState::Ready(entries) => format!("{} / {} người chơi", self.visible.len(), entries.len()),
            _ => String::new(),
        };
        v_flex()
            .size_full()
            .gap(px(10.))
            .child(crate::ui::ui_layout::page_header("Bảng xếp hạng", Some(count.into()), cx))
            .child(self.render_top_bar(cx))
            .children(self.cutoffs.as_ref().map(|c| leaderboard_cutoffs_bar::cutoffs_bar(self.region, c, cx)))
            .child(body)
    }
}
