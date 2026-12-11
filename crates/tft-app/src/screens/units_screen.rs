//! "Tướng" page: MetaTFT-style champion table (tier badge, cost, avg place, top 4 / win / play
//! rate, games, most used items). Search by champion or trait name, cost filter chips, sortable
//! headers; clicking a row (or Enter) opens the champion's detail modal (`unit_detail_view` in the
//! shared entity modal) instead of expanding the row. The filtered/sorted row list is cached
//! and only rebuilt when the snapshot, search, cost filter or sort changes.

use crate::app_navigation::{NavTarget, navigate};
use crate::comp_view_parts::{cost_color, link_with_tip, new_search_input, no_results, search_box};
use crate::design_tokens::{grade_color, radius, text_size, tokens};
use crate::format_helpers::{avg_place, fmt_games, pct1};
use crate::entity_hover_card::with_card;
use crate::game_icons::{IconKind, game_icon, game_icon_card};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, ui_button};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::*;
use std::cmp::Ordering;
use std::rc::Rc;
use tft_core::meta_snapshot::{CompStats, MetaSnapshot};
use tft_core::text_search::{SearchKey, normalize};

/// Sortable table columns.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SortKey {
    Name,
    Cost,
    Avg,
    Top4,
    Win,
    Play,
    Games,
}

impl SortKey {
    /// Natural first direction: ascending for name/cost/avg place, descending for rates.
    fn default_asc(self) -> bool {
        matches!(self, SortKey::Name | SortKey::Cost | SortKey::Avg)
    }
}

/// Tier letter derived from avg-place rank.
#[derive(Clone, Copy)]
enum Tier {
    S,
    A,
    B,
    C,
    D,
}

impl Tier {
    fn letter(self) -> &'static str {
        match self {
            Tier::S => "S",
            Tier::A => "A",
            Tier::B => "B",
            Tier::C => "C",
            Tier::D => "D",
        }
    }
    fn color(self) -> Hsla {
        grade_color(self.letter().chars().next().unwrap_or('D'))
    }
}

/// Top 10% S, next 20% A, next 30% B, next 25% C, rest D (by rank of avg place, lower is better).
fn assign_tiers(avgs: &[f64]) -> Vec<Tier> {
    let n = avgs.len();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| avgs[a].partial_cmp(&avgs[b]).unwrap_or(Ordering::Equal));
    let mut tiers = vec![Tier::D; n];
    for (rank, &i) in order.iter().enumerate() {
        let f = rank as f64 / n as f64;
        tiers[i] = if f < 0.10 { Tier::S } else if f < 0.30 { Tier::A } else if f < 0.60 { Tier::B } else if f < 0.85 { Tier::C } else { Tier::D };
    }
    tiers
}

/// One champion row, precomputed from the snapshot.
struct Row {
    id: String,
    name: String,
    cost: u8,
    traits: Vec<String>,
    /// Normalized champion + trait names for the search box.
    search: SearchKey,
    items: Vec<String>,
    stats: CompStats,
    play: f64,
    tier: Tier,
}

pub struct UnitsScreen {
    snapshot: Option<Rc<MetaSnapshot>>,
    search: Entity<InputState>,
    query: String,
    cost: Option<u8>,
    sort: SortKey,
    asc: bool,
    /// Dev hook `TFT_UNITS_SELECT` is applied once, with the first snapshot.
    env_select_done: bool,
    /// Highlighted champion id (Up/Down in the search box, last clicked, cross-link target);
    /// Enter opens its detail modal.
    cursor: Option<String>,
    /// All rows of the snapshot.
    rows: Vec<Row>,
    /// Indices into `rows`: filtered + sorted, rebuilt by `refresh`.
    view: Vec<usize>,
    list_scroll: ScrollHandle,
    /// Set by `focus_unit` (no window there): the search box is emptied on the next render.
    clear_search: bool,
    _subscription: Subscription,
}

impl UnitsScreen {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = new_search_input("Tìm tướng hoặc tộc/hệ...", window, cx);
        let subscription = cx.subscribe(&search, |this, search, event: &InputEvent, cx| {
            match event {
                InputEvent::Change => {
                    this.query = normalize(&search.read(cx).value());
                    this.cursor = None;
                    this.refresh();
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    this.activate_cursor(cx);
                    cx.notify();
                }
                _ => {}
            }
        });
        Self {
            snapshot: None,
            search,
            query: String::new(),
            cost: None,
            sort: SortKey::Avg,
            asc: true,
            env_select_done: false,
            cursor: None,
            rows: Vec::new(),
            view: Vec::new(),
            list_scroll: ScrollHandle::new(),
            clear_search: false,
            _subscription: subscription,
        }
    }

    pub fn set_snapshot(&mut self, snapshot: Rc<MetaSnapshot>, cx: &mut Context<Self>) {
        let avgs: Vec<f64> = snapshot.unit_stats.iter().map(|s| s.stats.avg_place).collect();
        let tiers = assign_tiers(&avgs);
        self.rows = snapshot
            .unit_stats
            .iter()
            .zip(tiers)
            .map(|(s, tier)| {
                let info = snapshot.units.get(&s.id);
                let name = snapshot.unit_name(&s.id);
                let traits = info.map(|u| u.traits.clone()).unwrap_or_default();
                let trait_names: Vec<String> = traits.iter().map(|t| snapshot.trait_name(t)).collect();
                let search = SearchKey::new(std::iter::once(name.as_str()).chain(trait_names.iter().map(String::as_str)));
                Row {
                    id: s.id.clone(),
                    cost: snapshot.unit_cost(&s.id),
                    items: info.map(|u| u.best_items.clone()).unwrap_or_default(),
                    name,
                    traits,
                    search,
                    stats: s.stats,
                    play: s.play_rate,
                    tier,
                }
            })
            .collect();
        self.snapshot = Some(snapshot);
        self.refresh();
        // Dev aid for screenshots without a mouse: `TFT_UNITS_SELECT=DA_Rakan19` highlights that champion.
        if !std::mem::replace(&mut self.env_select_done, true) {
            if let Ok(id) = std::env::var("TFT_UNITS_SELECT") {
                self.focus_unit(id.trim(), cx);
            }
        }
        cx.notify();
    }

    /// Rebuilds the cached filtered + sorted index list.
    fn refresh(&mut self) {
        let (query, cost, sort, asc) = (&self.query, self.cost, self.sort, self.asc);
        let mut view: Vec<usize> =
            (0..self.rows.len()).filter(|&i| cost.is_none_or(|c| self.rows[i].cost == c) && self.rows[i].search.matches(query)).collect();
        let cmp_f = |a: f64, b: f64| a.partial_cmp(&b).unwrap_or(Ordering::Equal);
        view.sort_by(|&a, &b| {
            let (x, y) = (&self.rows[a], &self.rows[b]);
            let ord = match sort {
                SortKey::Name => x.name.cmp(&y.name),
                SortKey::Cost => x.cost.cmp(&y.cost),
                SortKey::Avg => cmp_f(x.stats.avg_place, y.stats.avg_place),
                SortKey::Top4 => cmp_f(x.stats.top4, y.stats.top4),
                SortKey::Win => cmp_f(x.stats.win, y.stats.win),
                SortKey::Play => cmp_f(x.play, y.play),
                SortKey::Games => cmp_f(x.stats.games, y.stats.games),
            };
            (if asc { ord } else { ord.reverse() }).then_with(|| x.name.cmp(&y.name))
        });
        self.view = view;
    }

    /// Position of the keyboard cursor inside `view`, if it is still visible.
    fn cursor_pos(&self) -> Option<usize> {
        let id = self.cursor.as_ref()?;
        self.view.iter().position(|&i| self.rows[i].id == *id)
    }

    /// Up/Down in the search box: move the highlighted row and keep it in view.
    fn move_cursor(&mut self, delta: isize) {
        let len = self.view.len();
        if len == 0 {
            return;
        }
        let next = match self.cursor_pos() {
            None => if delta > 0 { 0 } else { len - 1 },
            Some(p) => (p as isize + delta).clamp(0, len as isize - 1) as usize,
        };
        self.cursor = Some(self.rows[self.view[next]].id.clone());
        self.list_scroll.scroll_to_item(next);
    }

    /// Enter in the search box: open the highlighted row's detail modal (first match when none).
    fn activate_cursor(&mut self, cx: &App) {
        let pos = self.cursor_pos().or(if self.view.is_empty() { None } else { Some(0) });
        let Some(pos) = pos else { return };
        let id = self.rows[self.view[pos]].id.clone();
        navigate(NavTarget::Unit(id.clone()), cx);
        self.cursor = Some(id);
        self.list_scroll.scroll_to_item(pos);
    }

    fn set_sort(&mut self, key: SortKey) {
        if self.sort == key {
            self.asc = !self.asc;
        } else {
            self.sort = key;
            self.asc = key.default_asc();
        }
        self.refresh();
    }

    fn cost_chip(&self, label: &str, cost: Option<u8>, cx: &mut Context<Self>) -> Stateful<Div> {
        let variant = if self.cost == cost { ButtonVariant::Selected } else { ButtonVariant::Secondary };
        ui_button(SharedString::from(format!("unit-cost-{label}")), variant, ButtonSize::Sm, false, false, cx).child(label.to_string()).on_click(cx.listener(
            move |this, _, _, cx| {
                this.cost = cost;
                this.refresh();
                cx.notify();
            },
        ))
    }

    /// Fixed-width cell (`w == 0.` = flexible name column).
    fn cell(w: f32) -> Div {
        if w == 0. { h_flex().flex_1().min_w(px(220.)).items_center().gap(px(8.)) } else { h_flex().w(px(w)).flex_none().items_center().justify_end() }
    }

    fn header_cell(&self, label: &str, w: f32, key: SortKey, cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        let arrow = if self.sort == key { if self.asc { " ▲" } else { " ▼" } } else { "" };
        let active = self.sort == key;
        Self::cell(w)
            .id(SharedString::from(format!("unit-th-{label}")))
            .cursor_pointer()
            .text_size(px(text_size::caption()))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(if active { tk.text } else { tk.text_secondary })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.set_sort(key);
                cx.notify();
            }))
            .child(format!("{label}{arrow}"))
    }

    /// Small item icon: tooltip = name, click opens the item page.
    fn item_icon(snapshot: &MetaSnapshot, row_id: &str, item: &str, size: f32, cx: &App) -> Stateful<Div> {
        link_with_tip(
            SharedString::from(format!("unit-item-{row_id}-{item}-{size}")),
            NavTarget::Item(item.to_string()),
            game_icon(snapshot, IconKind::Item, item, size, cx),
            format!("{} · Xem chi tiết", snapshot.item_name(item)),
        )
    }

    fn render_row(&self, snapshot: &MetaSnapshot, row: &Row, narrow: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        let active = self.cursor.as_deref() == Some(row.id.as_str());
        let id = row.id.clone();
        let trait_names = row.traits.iter().map(|t| snapshot.trait_name(t)).collect::<Vec<_>>().join(" · ");
        let st = &row.stats;
        let num = |w: f32, text: String| Self::cell(w).text_size(px(text_size::body())).child(text);
        let line = h_flex()
            .id(SharedString::from(format!("unit-row-{}", row.id)))
            .items_center()
            .gap(px(8.))
            .px(px(10.))
            .py(px(4.))
            .cursor_pointer()
            .rounded(px(radius::MD))
            .border_1()
            .border_color(if active { tk.accent_text } else { hsla(0., 0., 0., 0.) })
            .when(active, |d| d.bg(tk.selected))
            .hover(|s| s.bg(tk.hover))
            .on_click(cx.listener(move |this, _, _, cx| {
                // The champion detail opens in the shared modal (no inline expansion); the keyboard
                // cursor follows the click, so Enter acts on the clicked row.
                this.cursor = Some(id.clone());
                navigate(NavTarget::Unit(id.clone()), cx);
                cx.notify();
            }))
            .child(
                div()
                    .flex_none()
                    .w(px(24.))
                    .h(px(22.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(radius::MD))
                    .bg(row.tier.color())
                    .text_color(rgb(0x1a1a1a))
                    .text_size(px(text_size::caption()))
                    .font_weight(FontWeight::BOLD)
                    .child(row.tier.letter()),
            )
            .child(
                Self::cell(0.)
                    .child(game_icon_card(snapshot, IconKind::Champion, &row.id, 32., "unit-row", cx))
                    .child(with_card(
                        v_flex()
                            .id(SharedString::from(format!("unit-name-{}", row.id)))
                            .min_w_0()
                            .child(div().text_size(px(text_size::body())).font_weight(FontWeight::SEMIBOLD).child(row.name.clone()))
                            .child(div().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(trait_names)),
                        IconKind::Champion,
                        &row.id,
                    )),
            )
            // Narrow window (docked half-screen): cost shows as the portrait border, drop the
            // cost / play-rate / games columns.
            .when(!narrow, |d| d.child(Self::cell(50.).text_color(cost_color(row.cost)).font_weight(FontWeight::SEMIBOLD).child(format!("{}", row.cost))))
            .child(num(70., avg_place(st.avg_place)))
            .child(num(70., pct1(st.top4)))
            .child(num(70., pct1(st.win)))
            .when(!narrow, |d| d.child(num(80., pct1(row.play))).child(num(70., fmt_games(st.games))))
            .child(
                Self::cell(120.)
                    .justify_start()
                    .gap(px(4.))
                    .children(row.items.iter().take(3).map(|i| Self::item_icon(snapshot, &row.id, i, 32., cx))),
            );
        line
    }
}

impl Render for UnitsScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        if std::mem::take(&mut self.clear_search) {
            self.search.update(cx, |input, cx| input.set_value("", window, cx));
        }
        let Some(snapshot) = self.snapshot.clone() else {
            return div().p(px(24.)).text_color(tk.text_secondary).child("Đang tải dữ liệu...").into_any_element();
        };
        // Sidebar is 56-190px wide: below 1100px of window the full table (about 860px) would overflow.
        let narrow = window.viewport_size().width < px(1100.);
        let rows: Vec<AnyElement> = self.view.iter().map(|&i| self.render_row(&snapshot, &self.rows[i], narrow, cx).into_any_element()).collect();
        let empty = rows.is_empty();
        let raw_query = self.search.read(cx).value();
        // Cost chips come from the data (each season has its own costs, e.g. Set 19's 7-cost units).
        let mut costs: Vec<u8> = self.rows.iter().map(|r| r.cost).filter(|c| *c > 0).collect();
        costs.sort_unstable();
        costs.dedup();
        let chips: Vec<(String, Option<u8>)> =
            std::iter::once(("Tất cả".to_string(), None)).chain(costs.into_iter().map(|c| (c.to_string(), Some(c)))).collect();
        v_flex()
            .size_full()
            .min_h_0()
            .gap(px(8.))
            .child(
                h_flex()
                    .items_center()
                    .flex_wrap()
                    .gap(px(8.))
                    // Capture phase: Up/Down never reach the input's own cursor handling.
                    .capture_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                        let k = &ev.keystroke;
                        if k.modifiers.control || k.modifiers.alt || k.modifiers.platform {
                            return;
                        }
                        match k.key.as_str() {
                            "down" => this.move_cursor(1),
                            "up" => this.move_cursor(-1),
                            _ => return,
                        }
                        cx.notify();
                        cx.stop_propagation();
                    }))
                    .child(search_box(&self.search, Some(300.), cx))
                    .child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child("Giá:"))
                    .children(chips.iter().map(|(label, cost)| self.cost_chip(label, *cost, cx))),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(10.))
                    .py(px(4.))
                    .mr(px(crate::ui::ui_layout::SCROLL_GUTTER))
                    .border_b_1()
                    .border_color(tk.border)
                    .child(div().flex_none().w(px(24.)).text_size(px(text_size::caption())).text_color(tk.text_secondary).child("Bậc"))
                    .child(self.header_cell("Tướng", 0., SortKey::Name, cx))
                    .when(!narrow, |d| d.child(self.header_cell("Giá", 50., SortKey::Cost, cx)))
                    .child(self.header_cell("Hạng TB", 70., SortKey::Avg, cx))
                    .child(self.header_cell("Top 4", 70., SortKey::Top4, cx))
                    .child(self.header_cell("Nhất", 70., SortKey::Win, cx))
                    .when(!narrow, |d| d.child(self.header_cell("Tỉ lệ chơi", 80., SortKey::Play, cx)).child(self.header_cell("Số trận", 70., SortKey::Games, cx)))
                    .child(div().flex_none().w(px(120.)).text_size(px(text_size::caption())).font_weight(FontWeight::SEMIBOLD).text_color(tk.text_secondary).child("Đồ hay dùng")),
            )
            .child(
                // Non-scrolling parent carries the scrollbar so the thumb stays put while rows scroll.
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        v_flex()
                            .id("units-list")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.list_scroll)
                            .pr(px(crate::ui::ui_layout::SCROLL_GUTTER))
                            .gap(px(2.))
                            .children(rows)
                            .when(empty, |d| d.child(no_results("tướng", &raw_query, cx))),
                    )
                    .vertical_scrollbar(&self.list_scroll),
            )
            .into_any_element()
    }
}

impl UnitsScreen {
    /// Cross-link / palette target: show this champion (select it, clear filters hiding it, scroll to it).
    pub fn focus_unit(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(row) = self.rows.iter().find(|r| r.id == id) else { return };
        // Clear the search and the cost chip if it would hide this champion.
        self.query.clear();
        self.clear_search = true;
        if self.cost.is_some_and(|c| c != row.cost) {
            self.cost = None;
        }
        self.cursor = Some(id.to_string());
        self.refresh();
        if let Some(pos) = self.view.iter().position(|&i| self.rows[i].id == id) {
            self.list_scroll.scroll_to_top_of_item(pos);
        }
        cx.notify();
    }
}

impl UnitsScreen {
    /// Called when the page is opened (sidebar, Ctrl+1..8, "/"): focus + select-all the page's
    /// search box so typing starts a lookup immediately. No-op on pages without one.
    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.read(cx).focus_handle(cx).focus(window, cx);
        self.search.update(cx, |input, cx| input.select_all(window, cx));
        cx.notify();
    }
}
