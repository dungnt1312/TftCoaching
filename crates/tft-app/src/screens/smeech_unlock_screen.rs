//! "Mở khóa Smeech" page: pick the champions you already play (e.g. Lucian + Bard) and the
//! emblems you hold; the page lists boards built around them that reach the trait-count unlock
//! (search in `tft_core::trait_unlock_planner`, run off the UI thread). Picker on the left,
//! results on the right so every click shows its effect at once.

use crate::app_navigation::{NavTarget, navigate};
use crate::comp_view_parts::new_search_input;
use crate::screens::builder_screen::BuilderScreen;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::*;
use std::rc::Rc;
use std::sync::Arc;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::team_planner_board::emblem_trait;
use tft_core::text_search::normalize;
use tft_core::trait_unlock_planner::{TraitUnlockGoal, UnlockBoard, UnlockSearch, find_unlock_boards, trait_unlock_goal};

#[path = "smeech_unlock/mod.rs"]
mod smeech_unlock;

/// Result cards shown.
const MAX_RESULTS: usize = 40;
/// Costs never suggested: 6+ costs are set mechanics, not shop champions.
const ALWAYS_EXCLUDED_COSTS: [u8; 5] = [6, 7, 8, 9, 10];

/// Left panel tab.
#[derive(Clone, Copy, PartialEq)]
enum PickTab {
    Units,
    Emblems,
}

pub struct SmeechUnlockScreen {
    snapshot: Option<Rc<MetaSnapshot>>,
    /// `Send` copy of the snapshot for the background search.
    shared: Option<Arc<MetaSnapshot>>,
    goal: Option<TraitUnlockGoal>,
    /// Champions every board must contain, in click order.
    pinned: Vec<String>,
    /// Emblem item ids held (duplicates allowed).
    emblems: Vec<String>,
    exclude_4: bool,
    exclude_5: bool,
    exclude_locked: bool,
    results: Vec<UnlockBoard>,
    searching: bool,
    /// Bumped per search; stale results are dropped.
    generation: u64,
    tab: PickTab,
    search: Entity<InputState>,
    /// Normalized picker filter (champion / trait / emblem name).
    query: String,
    /// One-line feedback ("Xếp đội hình đang trống").
    notice: Option<String>,
    builder: Entity<BuilderScreen>,
    _subscription: Subscription,
}

impl SmeechUnlockScreen {
    pub fn new(builder: Entity<BuilderScreen>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = new_search_input("Tìm tướng, tộc/hệ hoặc ấn...", window, cx);
        let subscription = cx.subscribe_in(&search, window, |this, search, event: &InputEvent, _, cx| {
            if let InputEvent::Change = event {
                this.query = normalize(&search.read(cx).value());
                cx.notify();
            }
        });
        Self {
            snapshot: None,
            shared: None,
            goal: None,
            pinned: Vec::new(),
            emblems: Vec::new(),
            exclude_4: false,
            exclude_5: false,
            exclude_locked: false,
            results: Vec::new(),
            searching: false,
            generation: 0,
            tab: PickTab::Units,
            search,
            query: String::new(),
            notice: None,
            builder,
            _subscription: subscription,
        }
    }

    pub fn set_snapshot(&mut self, snapshot: Rc<MetaSnapshot>, shared: Arc<MetaSnapshot>, cx: &mut Context<Self>) {
        self.goal = trait_unlock_goal(&snapshot);
        // A new set: drop picks the snapshot no longer knows.
        self.pinned.retain(|u| snapshot.units.contains_key(u));
        self.emblems.retain(|e| snapshot.items.contains_key(e));
        // Dev aid for screenshots: `TFT_SMEECH_PINS=Lucian,Bard` pre-picks champions by name.
        if let (true, Ok(names)) = (self.pinned.is_empty(), std::env::var("TFT_SMEECH_PINS")) {
            let pool = snapshot.champion_pool();
            self.pinned = names.split(',').filter_map(|n| pool.iter().find(|(_, u)| u.name.eq_ignore_ascii_case(n.trim())).map(|(id, _)| id.to_string())).collect();
        }
        self.snapshot = Some(snapshot);
        self.shared = Some(shared);
        self.search(cx);
    }

    /// Ctrl+F / page switch: cursor in the picker search box.
    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.read(cx).focus_handle(cx).focus(window, cx);
        self.search.update(cx, |input, cx| input.select_all(window, cx));
        cx.notify();
    }

    fn slots(&self) -> usize {
        self.goal.as_ref().map_or(9, |g| usize::from(g.level))
    }

    fn query(&self) -> UnlockSearch {
        let mut exclude_costs = ALWAYS_EXCLUDED_COSTS.to_vec();
        if self.exclude_4 {
            exclude_costs.push(4);
        }
        if self.exclude_5 {
            exclude_costs.push(5);
        }
        let emblems = match &self.snapshot {
            Some(s) => self.emblems.iter().filter_map(|e| emblem_trait(s, e)).collect(),
            None => Vec::new(),
        };
        UnlockSearch { pinned: self.pinned.clone(), emblems, exclude_costs, exclude_locked: self.exclude_locked, max_results: MAX_RESULTS }
    }

    /// Re-runs the board search in the background for the current picks.
    fn search(&mut self, cx: &mut Context<Self>) {
        let (Some(shared), Some(goal)) = (self.shared.clone(), self.goal.clone()) else {
            self.results.clear();
            cx.notify();
            return;
        };
        self.generation += 1;
        let generation = self.generation;
        let query = self.query();
        self.searching = true;
        cx.spawn(async move |this, cx| {
            let boards = cx.background_spawn(async move { find_unlock_boards(&shared, &goal, &query) }).await;
            this.update(cx, |this, cx| {
                if this.generation == generation {
                    this.results = boards;
                    this.searching = false;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn toggle_pin(&mut self, unit: &str, cx: &mut Context<Self>) {
        self.notice = None;
        if let Some(pos) = self.pinned.iter().position(|u| u == unit) {
            self.pinned.remove(pos);
        } else if self.pinned.len() < self.slots() {
            self.pinned.push(unit.to_string());
        } else {
            self.notice = Some(format!("Đã đủ {} tướng — bỏ bớt trước khi chọn thêm.", self.slots()));
            cx.notify();
            return;
        }
        self.search(cx);
    }

    fn add_emblem(&mut self, item: &str, cx: &mut Context<Self>) {
        if self.emblems.len() < self.slots() {
            self.emblems.push(item.to_string());
            self.search(cx);
        }
    }

    /// Removes one copy of `item`.
    fn remove_emblem(&mut self, item: &str, cx: &mut Context<Self>) {
        if let Some(pos) = self.emblems.iter().position(|e| e == item) {
            self.emblems.remove(pos);
            self.search(cx);
        }
    }

    fn clear_picks(&mut self, cx: &mut Context<Self>) {
        self.pinned.clear();
        self.emblems.clear();
        self.notice = None;
        self.search(cx);
    }

    /// Pins the champions (and emblems) currently on the "Xếp đội hình" board.
    fn import_from_builder(&mut self, cx: &mut Context<Self>) {
        let builder = self.builder.read(cx);
        let board = builder.board();
        let units = board.units();
        if units.is_empty() {
            self.notice = Some("Bàn \"Xếp đội hình\" đang trống.".into());
            cx.notify();
            return;
        }
        let emblems: Vec<String> = match &self.snapshot {
            Some(s) => board.cells.iter().flatten().flat_map(|p| p.items.iter()).filter(|i| emblem_trait(s, i).is_some()).cloned().collect(),
            None => Vec::new(),
        };
        let slots = self.slots();
        self.notice = (units.len() > slots).then(|| format!("Bàn có {} tướng — chỉ lấy {slots} tướng đầu.", units.len()));
        self.pinned = units.into_iter().take(slots).collect();
        self.emblems = emblems.into_iter().take(slots).collect();
        self.search(cx);
    }

    /// Puts the board (and the held emblems) in "Xếp đội hình" and opens that page.
    fn open_in_builder(&mut self, board: &UnlockBoard, cx: &mut Context<Self>) {
        let units = board.units.clone();
        let emblems = self.emblems.clone();
        self.builder.update(cx, |b, cx| b.load_board(&units, &emblems, cx));
        navigate(NavTarget::OpenBuilder, cx);
    }
}

impl Render for SmeechUnlockScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        smeech_unlock::render_page(self, cx)
    }
}
