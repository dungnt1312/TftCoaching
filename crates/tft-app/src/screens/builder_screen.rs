//! "Xếp đội hình" (a modal of the "Đội hình" page, see `app_root_builder_modal.rs`), like MetaTFT's team builder: a 4×7 hex board (drag champions on, drag to
//! move/swap, right-click to remove, click to change stars), items dragged / clicked onto units
//! (emblems add their trait), the trait panel with breakpoints, the closest meta comps, and save /
//! share. The board model is `tft_core::team_planner_board`; it is kept in `team-planner.json`.
//! Views live in `screens/builder/*`.

use crate::comp_view_parts::new_search_input;
use crate::design_tokens::tokens;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::*;
use std::cell::Cell;
use std::rc::Rc;
use tft_core::comp_suggester::{Suggestion, suggest};
use tft_core::gep_player_state::{OwnedUnit, PlayerState};
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::team_builder::ActiveTrait;
use tft_core::team_planner_board::TeamBoard;
use tft_core::team_planner_store::{PlannerState, load_planner, planner_file_stamp, update_saved_teams};
use tft_core::text_search::normalize;

#[path = "builder/mod.rs"]
mod builder;

const TOP_SUGGESTIONS: usize = 3;
const ROW_GAP: f32 = 12.;

/// Bottom tab: champion pool or item pool.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum PoolTab {
    Units,
    Items,
}

pub struct BuilderScreen {
    pub(crate) snapshot: Option<Rc<MetaSnapshot>>,
    pub(crate) state: PlannerState,
    /// Hex that clicked items go to (the last placed / clicked unit).
    pub(crate) selected: Option<usize>,
    pub(crate) tab: PoolTab,
    pub(crate) search: Entity<InputState>,
    pub(crate) query: String,
    pub(crate) save_name: Entity<InputState>,
    pub(crate) saved_open: bool,
    /// One-line feedback under the toolbar ("Đã sao chép mã đội hình").
    pub(crate) notice: Option<String>,
    pub(crate) traits: Vec<ActiveTrait>,
    pub(crate) suggestions: Vec<Suggestion>,
    /// `team-planner.json` write time `state.saved` was read at (the AI chat saves teams too).
    saved_stamp: Option<std::time::SystemTime>,
    /// Page width measured while painting (sizes the hexes).
    page_width: Rc<Cell<f32>>,
    _subscription: Subscription,
}

impl BuilderScreen {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = new_search_input("Tìm tướng, tộc/hệ hoặc trang bị...", window, cx);
        let subscription = cx.subscribe_in(&search, window, |this, search, event: &InputEvent, _, cx| {
            if let InputEvent::Change = event {
                this.query = normalize(&search.read(cx).value());
                cx.notify();
            }
        });
        Self {
            snapshot: None,
            state: load_planner(),
            saved_stamp: planner_file_stamp(),
            selected: None,
            tab: PoolTab::Units,
            search,
            query: String::new(),
            save_name: new_search_input("Tên đội hình để lưu", window, cx),
            saved_open: false,
            notice: None,
            traits: Vec::new(),
            suggestions: Vec::new(),
            page_width: Rc::new(Cell::new(1000.)),
            _subscription: subscription,
        }
    }

    pub fn set_snapshot(&mut self, snapshot: Rc<MetaSnapshot>, cx: &mut Context<Self>) {
        // A new set: units the snapshot no longer knows are dropped from the board.
        for cell in self.state.current.cells.iter_mut() {
            if cell.as_ref().is_some_and(|p| !snapshot.units.contains_key(&p.unit)) {
                *cell = None;
            }
        }
        self.snapshot = Some(snapshot);
        self.recompute();
        cx.notify();
    }

    pub(crate) fn board(&self) -> &TeamBoard {
        &self.state.current
    }

    /// Recomputes traits + suggestions, saves the board, redraws. Call after every board change.
    pub(crate) fn board_changed(&mut self, cx: &mut Context<Self>) {
        self.recompute();
        self.change_saved(|_| {}, cx);
    }

    /// Writes the board on screen and applies `change` to the saved list as read from disk (the
    /// file is the source of truth: teams the AI chat saved meanwhile are kept), then redraws.
    pub(crate) fn change_saved(&mut self, change: impl FnOnce(&mut PlannerState), cx: &mut Context<Self>) {
        let current = self.state.current.clone();
        match update_saved_teams(|st| {
            st.current = current;
            change(st);
        }) {
            Ok(saved) => {
                self.state.saved = saved;
                self.saved_stamp = planner_file_stamp();
            }
            Err(err) => self.notice = Some(format!("{err:#}")),
        }
        cx.notify();
    }

    /// Re-reads the saved list when `team-planner.json` changed behind our back (AI chat save).
    pub fn refresh_saved_if_stale(&mut self, cx: &mut Context<Self>) {
        let stamp = planner_file_stamp();
        if stamp != self.saved_stamp {
            self.saved_stamp = stamp;
            self.state.saved = load_planner().saved;
            cx.notify();
        }
    }

    pub fn saved_teams(&self) -> &[tft_core::team_planner_store::SavedTeam] {
        &self.state.saved
    }

    /// Puts the saved team `name` on the board ("Mở" in the saved list / "Đội hình của tôi").
    pub fn open_saved(&mut self, name: &str, cx: &mut Context<Self>) {
        if let Some(team) = self.state.saved.iter().find(|t| t.name == name) {
            self.state.current = team.board.clone();
            self.selected = None;
            self.saved_open = false;
            self.board_changed(cx);
        }
    }

    pub fn delete_saved(&mut self, name: &str, cx: &mut Context<Self>) {
        let name = name.to_string();
        self.change_saved(move |st| st.delete_team(&name), cx);
    }

    fn recompute(&mut self) {
        let Some(s) = &self.snapshot else { return };
        let board = &self.state.current;
        self.traits = board.traits(s);
        self.suggestions = if board.is_empty() {
            Vec::new()
        } else {
            let units = board.cells.iter().flatten().map(|p| OwnedUnit { name: p.unit.clone(), star: p.star, items: p.items.clone() }).collect();
            suggest(s, &PlayerState { units, ..Default::default() }, TOP_SUGGESTIONS)
        };
    }

    pub(crate) fn add_unit(&mut self, unit: &str, cx: &mut Context<Self>) {
        match self.state.current.add(unit) {
            Some(cell) => self.selected = Some(cell),
            None => self.notice = Some("Bàn cờ đã đầy (28 ô).".into()),
        }
        self.board_changed(cx);
    }

    /// Replaces the board with `units` (placed front row first) and gives each emblem to the
    /// first champion lacking its trait ("Mở trong Xếp đội hình" from another page).
    pub fn load_board(&mut self, units: &[String], emblems: &[String], cx: &mut Context<Self>) {
        let snapshot = self.snapshot.clone();
        let board = &mut self.state.current;
        *board = TeamBoard::default();
        for unit in units {
            board.add(unit);
        }
        if let Some(s) = snapshot {
            for emblem in emblems {
                let Some(t) = tft_core::team_planner_board::emblem_trait(&s, emblem) else { continue };
                let lacks = |p: &tft_core::team_planner_board::PlacedUnit| {
                    let own = s.units.get(&p.unit).is_some_and(|u| u.traits.contains(&t));
                    let worn = p.items.iter().any(|i| tft_core::team_planner_board::emblem_trait(&s, i).as_ref() == Some(&t));
                    p.items.len() < tft_core::team_planner_board::MAX_ITEMS && !own && !worn
                };
                let holder = board.cells.iter().position(|c| c.as_ref().is_some_and(lacks));
                if let Some(cell) = holder {
                    board.add_item(cell, emblem);
                }
            }
        }
        self.selected = None;
        self.board_changed(cx);
    }

    /// Clicked item: goes to the selected unit (or the only unit on the board).
    pub(crate) fn add_item(&mut self, item: &str, cx: &mut Context<Self>) {
        let target = self.selected.filter(|c| self.board().cells.get(*c).is_some_and(Option::is_some)).or_else(|| {
            let mut occupied = self.board().cells.iter().enumerate().filter(|(_, c)| c.is_some()).map(|(i, _)| i);
            occupied.next().filter(|_| occupied.next().is_none())
        });
        match target {
            Some(cell) if self.state.current.add_item(cell, item) => self.notice = None,
            Some(_) => self.notice = Some("Tướng này đã đủ 3 trang bị.".into()),
            None => self.notice = Some("Bấm chọn một tướng trên bàn (hoặc kéo trang bị thả lên tướng).".into()),
        }
        self.board_changed(cx);
    }

    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.read(cx).focus_handle(cx).focus(window, cx);
        self.search.update(cx, |input, cx| input.select_all(window, cx));
        cx.notify();
    }
}

impl Render for BuilderScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let Some(snapshot) = self.snapshot.clone() else {
            return div().size_full().p(px(24.)).text_color(tk.text_secondary).child("Đang tải dữ liệu...").into_any_element();
        };
        self.refresh_saved_if_stale(cx);
        use builder::hex_board_view::{board_height_at, board_width_at, hex_width_for};
        use builder::planner_side_panels::{SUGGEST_PANEL_W, TRAIT_PANEL_W};
        let _ = window;
        // Width measured last frame (the chat panel and sidebar change it): suggestions sit beside
        // the board when they fit at a comfortable hex size, else below it.
        let page_w = self.page_width.get() - crate::ui::ui_layout::SCROLL_GUTTER;
        let beside = page_w >= TRAIT_PANEL_W + board_width_at(56.) + SUGGEST_PANEL_W + 2. * ROW_GAP;
        let board_w = page_w - TRAIT_PANEL_W - ROW_GAP - if beside { SUGGEST_PANEL_W + ROW_GAP } else { 0. };
        let hex_w = hex_width_for(board_w);
        let measured = self.page_width.clone();
        let tracker = canvas(
            move |bounds, window, _| {
                let w = f32::from(bounds.size.width);
                if (w - measured.get()).abs() > 1. {
                    measured.set(w);
                    window.refresh();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        // Trait panel as tall as the board (+ its hint line); the board centred in its column.
        let top = h_flex()
            .flex_none()
            .items_start()
            .gap(px(ROW_GAP))
            .child(self.render_trait_panel(&snapshot, board_height_at(hex_w) + 22., cx))
            .child(div().flex_1().min_w_0().flex().justify_center().child(self.render_hex_board(&snapshot, hex_w, cx)));
        v_flex()
            .id("builder-page")
            .relative()
            .size_full()
            .min_h_0()
            .overflow_y_scrollbar()
            .pr(px(crate::ui::ui_layout::SCROLL_GUTTER))
            .gap(px(10.))
            .child(tracker)
            .child(self.render_toolbar(cx))
            .child(if beside { top.child(self.render_suggestions(&snapshot, false, cx)) } else { top })
            .when(!beside, |d| d.child(self.render_suggestions(&snapshot, true, cx)))
            .child(self.render_pool(&snapshot, hex_w, cx))
            .into_any_element()
    }
}
