//! "Trang bị" page: MetaTFT-style item table per item kind (tabs), with recipe icons, avg place,
//! top 4 / win / play rate, games and a tier badge. Hovering an item name shows its description.
//! Items without stats are listed last with "—". The filtered/sorted row list is cached and only
//! rebuilt when the snapshot, tab, search or sort changes. Clicking a row (or Enter) opens the
//! MetaTFT-style item detail (`item_detail_view/`: holders, stages, change vs the previous patch)
//! in the shared entity modal instead of expanding the row.

use crate::app_navigation::{NavTarget, navigate};
use crate::comp_view_parts::{link_with_tip, new_search_input, no_results, search_box};
use crate::design_tokens::{grade_color, radius, text_size, tokens};
use crate::format_helpers::{avg_place, fmt_games, pct1};
use crate::entity_hover_card::with_card;
use crate::game_icons::{IconKind, game_icon, game_icon_card};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, ui_button};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::cmp::Ordering;
use std::collections::HashSet;
use std::rc::Rc;
use tft_core::meta_snapshot::{CompStats, ItemKind, MetaSnapshot};
use tft_core::text_search::{SearchKey, normalize};

/// Champions shown in the "Hay cầm" column (MetaTFT's "Popular Units").
const MAX_USED_BY: usize = 3;
/// Width of the "Hay cầm" column (three 24 px portraits).
const POPULAR_W: f32 = 90.;

/// Optional columns that fit the measured list width (the AI panel / docking can make the page
/// much narrower than the window). Base table ≈ 650 px; +90 "Hay cầm"; +150 play rate + games.
#[derive(Clone, Copy)]
struct Columns {
    popular: bool,
    rates: bool,
}

impl Columns {
    fn for_width(w: f32) -> Self {
        // 0 = not measured yet (first frame): show everything, the next frame corrects it.
        if w <= 0. {
            return Self { popular: true, rates: true };
        }
        Self { popular: w >= 760., rates: w >= 910. }
    }
}

/// Item kind tabs: (label, kind).
const TABS: [(&str, ItemKind); 6] = [
    ("Thành phẩm", ItemKind::Completed),
    ("Mảnh ghép", ItemKind::Component),
    ("Ấn", ItemKind::Emblem),
    ("Ánh Sáng", ItemKind::Radiant),
    ("Tạo Tác", ItemKind::Artifact),
    ("Khác", ItemKind::Other),
];

/// Sortable table columns.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SortKey {
    Name,
    Avg,
    Top4,
    Win,
    Play,
    Games,
}

impl SortKey {
    /// Natural first direction: ascending for name/avg place, descending for rates.
    fn default_asc(self) -> bool {
        matches!(self, SortKey::Name | SortKey::Avg)
    }
}

/// Tier letter derived from avg-place rank within the item kind.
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

/// Stats of an item that has been played.
struct ItemStats {
    stats: CompStats,
    play: f64,
    tier: Tier,
}

/// One item row, precomputed from the snapshot.
struct Row {
    id: String,
    name: String,
    /// Normalized name for the search box.
    search: SearchKey,
    /// Champions that list this item among their most used ones, best avg place first.
    used_by: Vec<String>,
    kind: ItemKind,
    recipe: Vec<String>,
    stat: Option<ItemStats>,
}

pub struct ItemsScreen {
    snapshot: Option<Rc<MetaSnapshot>>,
    search: Entity<InputState>,
    query: String,
    kind: ItemKind,
    sort: SortKey,
    asc: bool,
    rows: Vec<Row>,
    /// Indices into `rows`: filtered + sorted, rebuilt by `refresh`.
    view: Vec<usize>,
    /// Highlighted row (Up/Down in the search box, last clicked, cross-link target); Enter opens
    /// its detail modal.
    cursor: Option<String>,
    list_scroll: ScrollHandle,
    /// Set by `focus_item` (no window there): the search box is emptied on the next render.
    clear_search: bool,
    /// `TFT_ITEMS_SELECT` is applied once, on the first snapshot.
    env_select_done: bool,
    /// Width of the list area as painted last frame (decides the optional columns).
    list_width: Rc<std::cell::Cell<f32>>,
    _subscription: Subscription,
}

impl ItemsScreen {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = new_search_input("Tìm trang bị...", window, cx);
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
            kind: ItemKind::Completed,
            sort: SortKey::Avg,
            asc: true,
            rows: Vec::new(),
            view: Vec::new(),
            cursor: None,
            list_scroll: ScrollHandle::new(),
            clear_search: false,
            env_select_done: false,
            list_width: Rc::new(std::cell::Cell::new(0.)),
            _subscription: subscription,
        }
    }

    pub fn set_snapshot(&mut self, snapshot: Rc<MetaSnapshot>, cx: &mut Context<Self>) {
        let kind_of = |id: &str| snapshot.items.get(id).map_or(ItemKind::Other, |i| i.kind);
        // Tiers are ranked within each kind (components vs completed items are not comparable).
        let mut stat_of: std::collections::HashMap<&str, ItemStats> = std::collections::HashMap::new();
        for (_, kind) in TABS {
            let entries: Vec<_> = snapshot.item_stats.iter().filter(|s| kind_of(&s.id) == kind).collect();
            let avgs: Vec<f64> = entries.iter().map(|s| s.stats.avg_place).collect();
            for (s, tier) in entries.into_iter().zip(assign_tiers(&avgs)) {
                stat_of.insert(s.id.as_str(), ItemStats { stats: s.stats, play: s.play_rate, tier });
            }
        }
        let mut seen = HashSet::new();
        let mut rows = Vec::new();
        // Stats entries first (also covers ids missing from `items`), then items never played.
        let ids = snapshot.item_stats.iter().map(|s| s.id.as_str()).chain(snapshot.items.keys().map(String::as_str));
        for id in ids {
            if !seen.insert(id) {
                continue;
            }
            let info = snapshot.items.get(id);
            let name = snapshot.item_name(id);
            rows.push(Row {
                id: id.to_string(),
                search: SearchKey::new([name.as_str()]),
                used_by: snapshot
                    .unit_stats
                    .iter()
                    .filter(|u| snapshot.units.get(&u.id).is_some_and(|info| info.best_items.iter().any(|i| i == id)))
                    .map(|u| u.id.clone())
                    .take(MAX_USED_BY)
                    .collect(),
                name,
                kind: kind_of(id),
                recipe: info.map(|i| i.recipe.clone()).unwrap_or_default(),
                stat: stat_of.remove(id),
            });
        }
        self.rows = rows;
        self.snapshot = Some(snapshot);
        self.refresh();
        // Dev aid for screenshots without a mouse: `TFT_ITEMS_SELECT=<item id>` highlights that item.
        if !std::mem::replace(&mut self.env_select_done, true) {
            if let Ok(id) = std::env::var("TFT_ITEMS_SELECT") {
                self.focus_item(id.trim(), cx);
            }
        }
        cx.notify();
    }

    /// Rebuilds the cached filtered + sorted index list (unplayed items always last).
    fn refresh(&mut self) {
        let (query, kind, sort, asc) = (&self.query, self.kind, self.sort, self.asc);
        let mut view: Vec<usize> = (0..self.rows.len())
            .filter(|&i| self.rows[i].kind == kind && self.rows[i].search.matches(query))
            .collect();
        let cmp_f = |a: f64, b: f64| a.partial_cmp(&b).unwrap_or(Ordering::Equal);
        view.sort_by(|&a, &b| {
            let (x, y) = (&self.rows[a], &self.rows[b]);
            let (sx, sy) = match (&x.stat, &y.stat) {
                (Some(sx), Some(sy)) => (sx, sy),
                (Some(_), None) => return Ordering::Less,
                (None, Some(_)) => return Ordering::Greater,
                (None, None) => return x.name.cmp(&y.name),
            };
            let ord = match sort {
                SortKey::Name => x.name.cmp(&y.name),
                SortKey::Avg => cmp_f(sx.stats.avg_place, sy.stats.avg_place),
                SortKey::Top4 => cmp_f(sx.stats.top4, sy.stats.top4),
                SortKey::Win => cmp_f(sx.stats.win, sy.stats.win),
                SortKey::Play => cmp_f(sx.play, sy.play),
                SortKey::Games => cmp_f(sx.stats.games, sy.stats.games),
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
        navigate(NavTarget::Item(id.clone()), cx);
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

    fn kind_tab(&self, label: &str, kind: ItemKind, cx: &mut Context<Self>) -> Stateful<Div> {
        let variant = if self.kind == kind { ButtonVariant::Selected } else { ButtonVariant::Secondary };
        ui_button(SharedString::from(format!("item-kind-{label}")), variant, ButtonSize::Sm, false, false, cx).child(label.to_string()).on_click(cx.listener(
            move |this, _, _, cx| {
                this.kind = kind;
                this.refresh();
                cx.notify();
            },
        ))
    }

    /// Fixed-width cell (`w == 0.` = flexible name column).
    fn cell(w: f32) -> Div {
        if w == 0. { h_flex().flex_1().min_w(px(240.)).items_center().gap(px(8.)) } else { h_flex().w(px(w)).flex_none().items_center().justify_end() }
    }

    /// Sortable header cell; `key == None` is a plain label.
    fn header_cell(&self, label: &str, w: f32, key: Option<SortKey>, cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        let active = key.is_some() && key == Some(self.sort);
        let arrow = if active { if self.asc { " ▲" } else { " ▼" } } else { "" };
        Self::cell(w)
            .id(SharedString::from(format!("item-th-{label}")))
            .text_size(px(text_size::caption()))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(if active { tk.text } else { tk.text_secondary })
            .when_some(key, |d, key| {
                d.cursor_pointer().on_click(cx.listener(move |this, _, _, cx| {
                    this.set_sort(key);
                    cx.notify();
                }))
            })
            .child(format!("{label}{arrow}"))
    }

    fn render_row(&self, snapshot: &MetaSnapshot, row: &Row, cols: Columns, cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        let active = self.cursor.as_deref() == Some(row.id.as_str());
        let id = row.id.clone();
        let num = |w: f32, text: Option<String>| Self::cell(w).text_size(px(text_size::body())).child(text.unwrap_or_else(|| "—".into()));
        let st = row.stat.as_ref();
        let badge = div().flex_none().w(px(24.)).h(px(22.)).flex().items_center().justify_center().rounded(px(radius::MD)).text_size(px(text_size::caption())).font_weight(FontWeight::BOLD);
        let line = h_flex()
            .id(SharedString::from(format!("item-row-{}", row.id)))
            .items_center()
            .gap(px(8.))
            .px(px(10.))
            .min_h(px(crate::ui::ui_layout::TABLE_ROW_H))
            .rounded(px(radius::MD))
            .border_1()
            .border_color(if active { tk.accent_text } else { hsla(0., 0., 0., 0.) })
            .cursor_pointer()
            .when(active, |d| d.bg(tk.selected))
            .hover(|s| s.bg(tk.hover))
            .on_click(cx.listener(move |this, _, _, cx| {
                // The item detail opens in the shared modal (no inline expansion).
                this.cursor = Some(id.clone());
                navigate(NavTarget::Item(id.clone()), cx);
                cx.notify();
            }))
            .child(match st {
                Some(s) => badge.bg(s.tier.color()).text_color(rgb(0x1a1a1a)).child(s.tier.letter()),
                None => badge.text_color(tk.text_secondary).child("—"),
            })
            .child(
                Self::cell(0.).child(game_icon_card(snapshot, IconKind::Item, &row.id, 32., "item-row", cx)).child(with_card(
                    div().id(SharedString::from(format!("item-name-{}", row.id))).text_size(px(text_size::body())).font_weight(FontWeight::SEMIBOLD).child(row.name.clone()),
                    IconKind::Item,
                    &row.id,
                )),
            )
            .child(Self::cell(80.).justify_start().gap(px(4.)).children(row.recipe.iter().enumerate().map(|(i, c)| {
                link_with_tip(
                    SharedString::from(format!("item-recipe-{}-{i}", row.id)),
                    NavTarget::Item(c.clone()),
                    game_icon(snapshot, IconKind::Item, c, 24., cx),
                    format!("{} · Xem chi tiết", snapshot.item_name(c)),
                )
            })))
            .child(num(70., st.map(|s| avg_place(s.stats.avg_place))))
            .child(num(70., st.map(|s| pct1(s.stats.top4))))
            .child(num(70., st.map(|s| pct1(s.stats.win))))
            // Narrow list (docked half-screen, AI panel open): drop the play-rate and games columns.
            .when(cols.rates, |d| d.child(num(80., st.map(|s| pct1(s.play)))).child(num(70., st.map(|s| fmt_games(s.stats.games)))))
            // MetaTFT's "Popular Units": champions that list the item among their most built ones.
            .when(cols.popular, |d| d.child(Self::cell(POPULAR_W).justify_start().gap(px(3.)).children(row.used_by.iter().enumerate().map(|(i, u)| {
                link_with_tip(
                    SharedString::from(format!("item-pop-{}-{i}", row.id)),
                    NavTarget::Unit(u.clone()),
                    game_icon(snapshot, IconKind::Champion, u, 24., cx),
                    format!("{} · Xem chi tiết", snapshot.unit_name(u)),
                )
            }))));
        line
    }
}

impl Render for ItemsScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        if std::mem::take(&mut self.clear_search) {
            self.search.update(cx, |input, cx| input.set_value("", window, cx));
        }
        let Some(snapshot) = self.snapshot.clone() else {
            return div().p(px(24.)).text_color(tk.text_secondary).child("Đang tải dữ liệu...").into_any_element();
        };
        let cols = Columns::for_width(self.list_width.get());
        let measured = self.list_width.clone();
        let rows: Vec<AnyElement> = self.view.iter().map(|&i| self.render_row(&snapshot, &self.rows[i], cols, cx).into_any_element()).collect();
        let empty = rows.is_empty();
        let raw_query = self.search.read(cx).value();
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
                    .child(search_box(&self.search, Some(260.), cx))
                    .children(TABS.map(|(label, kind)| self.kind_tab(label, kind, cx))),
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
                    .child(self.header_cell("Trang bị", 0., Some(SortKey::Name), cx))
                    .child(self.header_cell("Công thức", 80., None, cx).justify_start())
                    .child(self.header_cell("Hạng TB", 70., Some(SortKey::Avg), cx))
                    .child(self.header_cell("Top 4", 70., Some(SortKey::Top4), cx))
                    .child(self.header_cell("Nhất", 70., Some(SortKey::Win), cx))
                    .when(cols.rates, |d| {
                        d.child(self.header_cell("Tỉ lệ chơi", 80., Some(SortKey::Play), cx)).child(self.header_cell("Số trận", 70., Some(SortKey::Games), cx))
                    })
                    .when(cols.popular, |d| d.child(self.header_cell("Hay cầm", POPULAR_W, None, cx).justify_start())),
            )
            // Scrollbar on the non-scrolling parent so the thumb stays put while the list scrolls.
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        v_flex()
                            .id("items-list")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.list_scroll)
                            .pr(px(crate::ui::ui_layout::SCROLL_GUTTER))
                            .gap(px(2.))
                            .children(rows)
                            .when(empty, |d| d.child(no_results("trang bị", &raw_query, cx))),
                    )
                    .vertical_scrollbar(&self.list_scroll)
                    // Measures the list area; repaints when its width changes.
                    .child(
                        canvas(
                            |_, _, _| (),
                            move |bounds, _, window, _| {
                                let w = f32::from(bounds.size.width);
                                if (measured.get() - w).abs() > 1. {
                                    measured.set(w);
                                    window.refresh();
                                }
                            },
                        )
                        .absolute()
                        .size_full(),
                    ),
            )
            .into_any_element()
    }
}

impl ItemsScreen {
    /// Cross-link / palette target: show this item (select it, clear filters hiding it, scroll to it).
    pub fn focus_item(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(row) = self.rows.iter().find(|r| r.id == id) else { return };
        // Clear the search and switch to the tab of the item's kind.
        self.query.clear();
        self.clear_search = true;
        self.kind = row.kind;
        self.cursor = Some(id.to_string());
        self.refresh();
        if let Some(pos) = self.view.iter().position(|&i| self.rows[i].id == id) {
            self.list_scroll.scroll_to_top_of_item(pos);
        }
        cx.notify();
    }
}

impl ItemsScreen {
    /// Called when the page is opened (sidebar, Ctrl+1..8, "/"): focus + select-all the page's
    /// search box so typing starts a lookup immediately. No-op on pages without one.
    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.read(cx).focus_handle(cx).focus(window, cx);
        self.search.update(cx, |input, cx| input.select_all(window, cx));
        cx.notify();
    }
}
