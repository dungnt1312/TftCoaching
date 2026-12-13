//! "Tộc / Hệ" page: sortable table of trait (tier) stats from the meta snapshot with a name
//! search, a "hide rare" filter and a side panel (description, breakpoints, champions). A row click
//! or Enter opens the trait detail modal (`trait_detail_view`).
//! The visible rows are cached and rebuilt only when snapshot, search, filter or sort changes.

use crate::app_navigation::{NavTarget, navigate};
use crate::comp_view_parts::{link, new_search_input, no_results, search_box, section_label};
use crate::design_tokens::{grade_color, radius, text_size, tokens};
use crate::format_helpers::{avg_place, fmt_games, pct1};
use crate::entity_hover_card::with_card;
use crate::game_icons::{IconKind, game_icon, game_icon_card};
use crate::ui::ui_badges::{Tone, ui_badge};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::*;
use std::cmp::Ordering;
use std::rc::Rc;
use crate::screens::comps_screen::comps_link_button;
use tft_core::comp_quick_filter::CompQuickFilter;
use tft_core::meta_snapshot::{CompStats, MetaSnapshot};
use tft_core::text_search::{SearchKey, normalize};

/// Trait tiers with a play rate under this share of boards count as "rare".
const RARE_PLAY_RATE: f64 = 0.005;
/// Tier badge letters S..D (colours: `design_tokens::grade_color`).
const GRADES: [char; 5] = ['S', 'A', 'B', 'C', 'D'];
const NUM_W: f32 = 76.;
/// Fixed "Mốc" column (units needed for the tier), so the name can never run into the numbers.
const UNITS_W: f32 = 44.;

#[derive(Clone, Copy, PartialEq, Eq)]
enum SortKey {
    Name,
    AvgPlace,
    Top4,
    Win,
    PlayRate,
    Games,
}

/// One table row (a trait at one tier).
struct Row {
    id: String,
    tier: u8,
    name: String,
    lower_name: String,
    /// Normalized name for the search box.
    search: SearchKey,
    units: u32,
    /// Index into `GRADES`.
    grade: usize,
    stats: CompStats,
    play_rate: f64,
}

pub struct TraitsScreen {
    snapshot: Option<Rc<MetaSnapshot>>,
    search: Entity<InputState>,
    query: String,
    hide_rare: bool,
    sort: SortKey,
    ascending: bool,
    /// All rows of the snapshot (grades computed once over the full list).
    all: Vec<Row>,
    /// Indices into `all` after filter + sort.
    visible: Vec<usize>,
    selected: Option<(String, u8)>,
    /// Champion ids having the selected trait, cheapest first.
    champions: Vec<String>,
    table_scroll: ScrollHandle,
    /// Set by `focus_trait` (no window there): the search box is emptied on the next render.
    clear_search: bool,
    _subscription: Subscription,
}

impl TraitsScreen {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = new_search_input("Tìm tộc / hệ...", window, cx);
        let subscription = cx.subscribe(&search, |this, search, event: &InputEvent, cx| {
            match event {
                InputEvent::Change => {
                    this.query = normalize(&search.read(cx).value());
                    this.refresh();
                    cx.notify();
                }
                // Enter: open the selected row (the first one when the selection is filtered out).
                InputEvent::PressEnter { .. } => this.open_selected(cx),
                _ => {}
            }
        });
        Self {
            snapshot: None,
            search,
            query: String::new(),
            hide_rare: true,
            sort: SortKey::AvgPlace,
            ascending: true,
            all: Vec::new(),
            visible: Vec::new(),
            selected: None,
            champions: Vec::new(),
            table_scroll: ScrollHandle::new(),
            clear_search: false,
            _subscription: subscription,
        }
    }

    pub fn set_snapshot(&mut self, snapshot: Rc<MetaSnapshot>, cx: &mut Context<Self>) {
        self.all = build_rows(&snapshot);
        self.snapshot = Some(snapshot);
        if self.selected.as_ref().is_none_or(|(id, t)| !self.all.iter().any(|r| &r.id == id && r.tier == *t)) {
            self.selected = self.all.first().map(|r| (r.id.clone(), r.tier));
        }
        self.refresh();
        self.refresh_champions();
        cx.notify();
    }

    /// Re-applies search, rare filter and sort to `all`.
    fn refresh(&mut self) {
        let mut visible: Vec<usize> = (0..self.all.len())
            .filter(|&i| {
                let r = &self.all[i];
                (!self.hide_rare || r.play_rate >= RARE_PLAY_RATE) && r.search.matches(&self.query)
            })
            .collect();
        let (all, key, asc) = (&self.all, self.sort, self.ascending);
        visible.sort_by(|&a, &b| {
            let (a, b) = (&all[a], &all[b]);
            let ord = match key {
                SortKey::Name => a.lower_name.cmp(&b.lower_name),
                SortKey::AvgPlace => a.stats.avg_place.partial_cmp(&b.stats.avg_place).unwrap_or(Ordering::Equal),
                SortKey::Top4 => a.stats.top4.partial_cmp(&b.stats.top4).unwrap_or(Ordering::Equal),
                SortKey::Win => a.stats.win.partial_cmp(&b.stats.win).unwrap_or(Ordering::Equal),
                SortKey::PlayRate => a.play_rate.partial_cmp(&b.play_rate).unwrap_or(Ordering::Equal),
                SortKey::Games => a.stats.games.partial_cmp(&b.stats.games).unwrap_or(Ordering::Equal),
            };
            if asc { ord } else { ord.reverse() }
        });
        self.visible = visible;
    }

    /// Caches the champions of the selected trait (cost, then name order from `champion_pool`).
    fn refresh_champions(&mut self) {
        self.champions = match (&self.snapshot, &self.selected) {
            (Some(s), Some((id, _))) => s.champion_pool().into_iter().filter(|(_, u)| u.traits.iter().any(|t| t == id)).map(|(uid, _)| uid.to_string()).collect(),
            _ => Vec::new(),
        };
    }

    /// Selects the `pos`-th visible row and scrolls it into view.
    fn select_at(&mut self, pos: usize, cx: &mut Context<Self>) {
        let Some(row) = self.visible.get(pos).map(|&i| &self.all[i]) else { return };
        self.selected = Some((row.id.clone(), row.tier));
        self.refresh_champions();
        self.table_scroll.scroll_to_item(pos);
        cx.notify();
    }

    /// Position of the selected row in the visible list.
    fn selected_pos(&self) -> Option<usize> {
        self.selected.as_ref().and_then(|(id, t)| self.visible.iter().position(|&i| self.all[i].id == *id && self.all[i].tier == *t))
    }

    /// Enter: opens the detail modal of the selected row (or the first visible one).
    fn open_selected(&mut self, cx: &mut Context<Self>) {
        let pos = self.selected_pos().unwrap_or(0);
        let Some(&i) = self.visible.get(pos) else { return };
        self.select_at(pos, cx);
        navigate(NavTarget::Trait(self.all[i].id.clone()), cx);
    }

    /// Up / Down in the search box: move the selection through the visible rows.
    fn move_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        if self.visible.is_empty() {
            return;
        }
        let next = self.selected_pos().map_or(0, |c| (c as isize + delta).clamp(0, self.visible.len() as isize - 1) as usize);
        self.select_at(next, cx);
    }

    /// Click on a header: same column flips direction, new column starts best-first.
    fn set_sort(&mut self, key: SortKey) {
        if self.sort == key {
            self.ascending = !self.ascending;
        } else {
            self.sort = key;
            self.ascending = matches!(key, SortKey::Name | SortKey::AvgPlace);
        }
        self.refresh();
    }

    fn header_cell(&self, label: &'static str, key: SortKey, cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        let arrow = if self.sort == key { if self.ascending { " ▲" } else { " ▼" } } else { "" };
        h_flex()
            .id(SharedString::from(format!("trait-sort-{label}")))
            .cursor_pointer()
            .text_size(px(text_size::caption()))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(if self.sort == key { tk.text } else { tk.text_secondary })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.set_sort(key);
                cx.notify();
            }))
            .child(format!("{label}{arrow}"))
    }

    fn num_header(&self, label: &'static str, key: SortKey, cx: &mut Context<Self>) -> impl IntoElement {
        self.header_cell(label, key, cx).w(px(NUM_W)).flex_none().justify_end()
    }

    fn table_row(&self, snapshot: &MetaSnapshot, row: &Row, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let selected = self.selected.as_ref().is_some_and(|(id, t)| *id == row.id && *t == row.tier);
        let key = (row.id.clone(), row.tier);
        let grade = GRADES[row.grade.min(GRADES.len() - 1)];
        let num = |text: String| div().w(px(NUM_W)).flex_none().text_right().child(text);
        h_flex()
            .id(SharedString::from(format!("trait-{}-{}", row.id, row.tier)))
            .items_center()
            .gap(px(8.))
            .px(px(10.))
            .min_h(px(crate::ui::ui_layout::TABLE_ROW_H))
            .rounded(px(radius::MD))
            .cursor_pointer()
            .when(selected, |d| d.bg(tk.selected))
            .hover(|s| s.bg(tk.hover))
            .on_click(cx.listener(move |this, _, _, cx| {
                // The trait detail opens in the shared modal, like the units / items pages; the
                // side panel follows the click.
                this.selected = Some(key.clone());
                this.refresh_champions();
                navigate(NavTarget::Trait(key.0.clone()), cx);
                cx.notify();
            }))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .w(px(24.))
                    .h(px(22.))
                    .rounded(px(radius::MD))
                    .bg(grade_color(grade))
                    .text_color(rgb(0x1a1a1a))
                    .text_size(px(text_size::caption()))
                    .font_weight(FontWeight::BOLD)
                    .child(grade.to_string()),
            )
            .child(game_icon_card(snapshot, IconKind::Trait, &row.id, 28., &format!("trait-row-{}", row.tier), cx))
            .child(with_card(
                div().id(SharedString::from(format!("trait-name-{}-{}", row.id, row.tier))).flex_1().min_w_0().truncate().child(row.name.clone()),
                IconKind::Trait,
                &row.id,
            ))
            .child(
                div()
                    .w(px(UNITS_W))
                    .flex_none()
                    .text_center()
                    .text_size(px(text_size::caption()))
                    .text_color(tk.text_secondary)
                    .child(row.units.to_string()),
            )
            .child(num(avg_place(row.stats.avg_place)))
            .child(num(pct1(row.stats.top4)))
            .child(num(pct1(row.stats.win)))
            .child(num(pct1(row.play_rate)))
            .child(num(fmt_games(row.stats.games)))
    }

    /// One breakpoint line: unit count pill + effect text; the viewed tier is highlighted.
    fn effect_row(units: u32, text: &str, active: bool, cx: &App) -> Div {
        let tk = tokens(cx);
        h_flex()
            .flex_none()
            .items_start()
            .gap(px(8.))
            .px(px(8.))
            .py(px(6.))
            .rounded(px(radius::MD))
            .border_1()
            .border_color(if active { tk.accent_text } else { gpui_kit::transparent_black() })
            .when(active, |d| d.bg(tk.selected))
            .child(
                div()
                    .w(px(24.))
                    .flex_none()
                    .text_center()
                    .text_size(px(text_size::body()))
                    .font_weight(FontWeight::BOLD)
                    .text_color(if active { tk.accent_text } else { tk.text_secondary })
                    .child(units.to_string()),
            )
            .child(div().flex_1().min_w_0().text_size(px(text_size::body())).child(text.to_string()))
    }

    fn detail(&self, snapshot: &MetaSnapshot, id: &str, tier: u8, cx: &App) -> Div {
        let info = snapshot.traits.get(id);
        let units = info.and_then(|i| i.breakpoints.get((tier as usize).wrapping_sub(1)).copied()).unwrap_or(tier as u32);
        let breakpoints = info.map(|i| i.breakpoints.iter().map(|b| b.to_string()).collect::<Vec<_>>().join(" / ")).unwrap_or_default();
        let effects = info.map(|i| i.effects.as_slice()).unwrap_or_default();
        v_flex()
            .gap(px(12.))
            .child(
                h_flex()
                    .gap(px(10.))
                    .items_center()
                    .child(game_icon(snapshot, IconKind::Trait, id, 48., cx))
                    .child(div().font_weight(FontWeight::BOLD).text_size(px(text_size::headline())).child(snapshot.trait_name(id))),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .child(ui_badge(format!("Mốc: {units} tướng"), Tone::Info, cx))
                    // The effect list below already lists every breakpoint.
                    .when(!breakpoints.is_empty() && effects.is_empty(), |d| d.child(ui_badge(breakpoints, Tone::Neutral, cx))),
            )
            .child(div().text_size(px(text_size::body())).child(info.map(|i| i.desc.clone()).unwrap_or_default()))
            .when(!effects.is_empty(), |d| {
                d.child(section_label("Hiệu ứng theo mốc", cx))
                    .child(v_flex().gap(px(4.)).children(effects.iter().map(|(n, text)| Self::effect_row(*n, text, *n == units, cx))))
            })
            .child(h_flex().child(comps_link_button(
                SharedString::from(format!("trait-detail-comps-{id}")),
                "Đội hình có tộc/hệ này",
                CompQuickFilter { traits: vec![id.to_string()], ..Default::default() },
                cx,
            )))
            .child(section_label("Tướng", cx))
            .child(h_flex().flex_wrap().gap(px(8.)).children(self.champions.iter().map(|c| {
                link(
                    SharedString::from(format!("trait-champ-{id}-{c}")),
                    NavTarget::Unit(c.clone()),
                    v_flex()
                        .w(px(64.))
                        .items_center()
                        .gap(px(2.))
                        .child(game_icon(snapshot, IconKind::Champion, c, 40., cx))
                        .child(div().w_full().overflow_hidden().whitespace_nowrap().text_ellipsis().text_center().text_size(px(text_size::micro())).child(snapshot.unit_name(c))),
                )
            })))
    }
}

/// Builds every table row; grade = quantile of average place (top 10% S, next 20% A, 30% B, 25% C, rest D).
fn build_rows(snapshot: &MetaSnapshot) -> Vec<Row> {
    let mut rows: Vec<Row> = snapshot
        .trait_stats
        .iter()
        .map(|t| {
            let name = snapshot.trait_name(&t.id);
            let units = snapshot.traits.get(&t.id).and_then(|i| i.breakpoints.get((t.tier as usize).wrapping_sub(1)).copied()).unwrap_or(t.tier as u32);
            Row { id: t.id.clone(), tier: t.tier, lower_name: name.to_lowercase(), search: SearchKey::new([name.as_str()]), name, units, grade: 0, stats: t.stats, play_rate: t.play_rate }
        })
        .collect();
    let mut order: Vec<usize> = (0..rows.len()).collect();
    order.sort_by(|&a, &b| rows[a].stats.avg_place.partial_cmp(&rows[b].stats.avg_place).unwrap_or(Ordering::Equal));
    let total = rows.len().max(1) as f64;
    for (rank, &i) in order.iter().enumerate() {
        let q = rank as f64 / total;
        rows[i].grade = if q < 0.10 { 0 } else if q < 0.30 { 1 } else if q < 0.60 { 2 } else if q < 0.85 { 3 } else { 4 };
    }
    rows
}

impl Render for TraitsScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        if std::mem::take(&mut self.clear_search) {
            self.search.update(cx, |input, cx| input.set_value("", window, cx));
        }
        let Some(snapshot) = self.snapshot.clone() else {
            return div().p(px(24.)).text_color(tk.text_secondary).child("Đang tải dữ liệu...").into_any_element();
        };
        let rows: Vec<AnyElement> = self.visible.iter().map(|&i| self.table_row(&snapshot, &self.all[i], cx).into_any_element()).collect();
        let empty = rows.is_empty();
        let raw_query = self.search.read(cx).value();
        let hide_rare = self.hide_rare;
        let selected = self.selected.clone();
        h_flex()
            .size_full()
            .min_h_0()
            .items_start()
            .gap(px(16.))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .gap(px(10.))
                    .child(
                        // Same toolbar shape as the units / items pages: search, then filters.
                        h_flex()
                            .flex_none()
                            .flex_wrap()
                            .items_center()
                            .gap(px(8.))
                            .child(search_box(&self.search, Some(300.), cx).capture_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                                let k = &ev.keystroke;
                                if k.modifiers.control || k.modifiers.alt || k.modifiers.platform {
                                    return;
                                }
                                match k.key.as_str() {
                                    "down" => this.move_selection(1, cx),
                                    "up" => this.move_selection(-1, cx),
                                    _ => return,
                                }
                                cx.stop_propagation();
                            })))
                            .child(crate::ui::ui_layout::toggle_button("traits-hide-rare", "Ẩn tộc hiếm", hide_rare, true, cx).on_click(cx.listener(|this, _, _, cx| {
                                this.hide_rare = !this.hide_rare;
                                this.refresh();
                                cx.notify();
                            }))),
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
                            .child(div().w(px(24.)).flex_none().text_size(px(text_size::caption())).text_color(tk.text_secondary).child("Bậc"))
                            .child(div().w(px(28.)).flex_none())
                            .child(self.header_cell("Tộc / Hệ", SortKey::Name, cx).flex_1())
                            .child(div().w(px(UNITS_W)).flex_none().text_center().text_size(px(text_size::caption())).font_weight(FontWeight::SEMIBOLD).text_color(tk.text_secondary).child("Mốc"))
                            .child(self.num_header("Hạng TB", SortKey::AvgPlace, cx))
                            .child(self.num_header("Top 4", SortKey::Top4, cx))
                            .child(self.num_header("Nhất", SortKey::Win, cx))
                            .child(self.num_header("Tỉ lệ chơi", SortKey::PlayRate, cx))
                            .child(self.num_header("Số trận", SortKey::Games, cx)),
                    )
                    .child(
                        // Non-scrolling parent carries the scrollbar so the thumb stays put while rows scroll.
                        div()
                            .relative()
                            .flex_1()
                            .min_h_0()
                            .child(
                                v_flex()
                                    .id("traits-table")
                                    .size_full()
                                    .overflow_y_scroll()
                                    .track_scroll(&self.table_scroll)
                                    .pr(px(crate::ui::ui_layout::SCROLL_GUTTER))
                                    .gap(px(2.))
                                    .children(rows)
                                    .when(empty, |d| d.child(no_results("tộc / hệ", &raw_query, cx))),
                            )
                            .vertical_scrollbar(&self.table_scroll),
                    ),
            )
            .child(
                div()
                    .id("trait-detail")
                    .w(px(340.))
                    .flex_none()
                    .h_full()
                    .overflow_y_scrollbar()
                    .p(px(14.))
                    .rounded(px(radius::LG))
                    .border_1()
                    .border_color(tk.border)
                    .bg(tk.surface)
                    .children(selected.map(|(id, tier)| self.detail(&snapshot, &id, tier, cx))),
            )
            .into_any_element()
    }
}

impl TraitsScreen {
    /// Cross-link / palette target: show this trait (select it, clear filters hiding it, scroll to it).
    pub fn focus_trait(&mut self, id: &str, cx: &mut Context<Self>) {
        // A trait has one row per tier: show the most played one.
        let Some(row) = self.all.iter().filter(|r| r.id == id).max_by(|a, b| a.play_rate.total_cmp(&b.play_rate)) else { return };
        let tier = row.tier;
        let key = (row.id.clone(), tier);
        if row.play_rate < RARE_PLAY_RATE {
            self.hide_rare = false;
        }
        self.query.clear();
        self.clear_search = true;
        self.selected = Some(key);
        self.refresh();
        self.refresh_champions();
        if let Some(pos) = self.visible.iter().position(|&i| self.all[i].id == id && self.all[i].tier == tier) {
            self.table_scroll.scroll_to_top_of_item(pos);
        }
        cx.notify();
    }
}

impl TraitsScreen {
    /// Called when the page is opened (sidebar, Ctrl+1..8, "/"): focus + select-all the page's
    /// search box so typing starts a lookup immediately. 
    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let handle = self.search.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        self.search.update(cx, |input, cx| input.select_all(window, cx));
    }
}
