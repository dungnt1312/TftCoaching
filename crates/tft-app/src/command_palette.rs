//! Ctrl+K command palette ("Tìm nhanh"): one search box over comps, champions, items, traits,
//! augments and the sidebar pages. The index (pre-normalized `SearchKey`s) is built once in `new()`;
//! each keystroke only scores + sorts it. Renders just the card — `AppRoot` draws scrim/position.
//! Keys: Up/Down (wrap) move the active row, Enter opens it, Esc closes; mouse hover/click work too.

use crate::app_assets::AppIcon;
use crate::app_navigation::{NavTarget, Page, navigate};
use crate::comp_view_parts::tier_badge;
use crate::design_tokens::{radius, text_size, tokens};
use crate::format_helpers::{avg_place, pct};
use crate::game_icons::{IconKind, game_icon};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::*;
use std::rc::Rc;
use tft_core::meta_snapshot::{CompTier, ItemKind, MetaComp, MetaSnapshot};
use tft_core::text_search::{SearchKey, normalize};

const CARD_W: f32 = 620.;
const CARD_MAX_H: f32 = 520.;
const LIST_MAX_H: f32 = 430.;
const ROW_H: f32 = 44.;
const MAX_RESULTS: usize = 40;
const EMPTY_QUERY_COMPS: usize = 8;
/// Average-place change below which a comp's trend counts as flat (same as the comps page).
const TREND_EPSILON: f64 = 0.05;

/// Every name a comp is found by: title, units, carry items, traits (mirrors the comps page's
/// search so "kayle guinsoo" gives the same answer in both places).
fn comp_search_key(s: &MetaSnapshot, comp: &MetaComp) -> SearchKey {
    let mut parts = vec![comp.title.clone()];
    parts.extend(comp.units.iter().map(|u| s.unit_name(u)));
    parts.extend(comp.carries.iter().flat_map(|c| c.items.iter()).map(|i| s.item_name(i)));
    parts.extend(comp.traits.iter().map(|(t, _)| s.trait_name(t)));
    SearchKey::new(parts.iter().map(String::as_str))
}

/// Entry type; declaration order is the tie-break order (Đội hình, Tướng, Trang bị, Tộc/Hệ, Lõi, Trang).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Group {
    Comp,
    Unit,
    Item,
    Trait,
    Augment,
    Page,
}

impl Group {
    fn label(self) -> &'static str {
        match self {
            Group::Comp => "Đội hình",
            Group::Unit => "Tướng",
            Group::Item => "Trang bị",
            Group::Trait => "Tộc / Hệ",
            Group::Augment => "Lõi",
            Group::Page => "Trang",
        }
    }
}

enum EntryIcon {
    Game(IconKind, String),
    Glyph(&'static str),
}

struct Entry {
    group: Group,
    target: NavTarget,
    icon: EntryIcon,
    title: SharedString,
    subtitle: SharedString,
    /// Title only (weighted higher) and title + aliases (unit / trait names).
    name_key: SearchKey,
    full_key: SearchKey,
    /// Comps only: tier letter + trend (avg-place delta, negative = improving) shown in the row.
    comp_meta: Option<(CompTier, Option<f64>)>,
}

/// Displayed list row: a section header or the n-th result.
enum Row {
    Header(&'static str),
    Result(usize),
}

pub struct CommandPalette {
    snapshot: Rc<MetaSnapshot>,
    input: Entity<InputState>,
    entries: Vec<Entry>,
    /// Indices into `entries`, in display order (grouped).
    results: Vec<usize>,
    rows: Vec<Row>,
    /// Position in `results`.
    active: usize,
    scroll: ScrollHandle,
    _subscription: Subscription,
}

fn page_glyph(page: Page) -> &'static str {
    match page {
        Page::Comps => "layers",
        Page::Units => "users",
        Page::Items => "assortment",
        Page::Augments => "sparkles",
        Page::Traits => "chart",
        Page::Recipes => "columns",
        Page::Player => "user",
        Page::Starter => "gift",
        Page::MetaShift => "activity",
        Page::Tools => "key",
        Page::Explorer => "search",
        Page::Leaderboard => "list",
        Page::SmeechUnlock => "lock",
        Page::Live => "activity",
    }
}

fn rarity_label(rarity: &str) -> String {
    match rarity {
        "Silver" => "Lõi Bạc".into(),
        "Gold" => "Lõi Vàng".into(),
        "Prismatic" => "Lõi Kim Cương".into(),
        other => format!("Lõi {other}"),
    }
}

/// "head · description" (the row truncates it to one line); just `head` without a description.
fn with_desc(head: String, desc: &str) -> String {
    if desc.is_empty() { head } else { format!("{head} · {desc}") }
}

/// Builds the whole searchable index once.
fn build_index(s: &MetaSnapshot) -> Vec<Entry> {
    let mut out = Vec::with_capacity(s.units.len() + s.items.len() + s.augments.len() + 64);
    // Khám phá's tabs (Biến động, Công cụ) stay findable by name.
    for page in Page::SIDEBAR.into_iter().chain([Page::MetaShift, Page::Tools]) {
        let key = SearchKey::new([page.label()]);
        out.push(Entry {
            group: Group::Page,
            target: NavTarget::Page(page),
            icon: EntryIcon::Glyph(page_glyph(page)),
            title: page.label().into(),
            subtitle: "Mở trang".into(),
            name_key: key.clone(),
            full_key: key,
            comp_meta: None,
        });
    }
    // The team builder is a modal of "Đội hình" now, still findable by its old page name.
    let key = SearchKey::new(["Xếp đội hình"]);
    out.push(Entry {
        group: Group::Page,
        target: NavTarget::OpenBuilder,
        icon: EntryIcon::Glyph("edit"),
        title: "Xếp đội hình".into(),
        subtitle: "Mở bàn xếp đội hình".into(),
        name_key: key.clone(),
        full_key: key,
        comp_meta: None,
    });
    for comp in &s.comps {
        let carry = comp.carries.first().map(|c| c.unit.as_str()).or(comp.units.first().map(String::as_str)).unwrap_or_default();
        out.push(Entry {
            group: Group::Comp,
            target: NavTarget::Comp(comp.id.clone()),
            icon: EntryIcon::Game(IconKind::Champion, carry.to_string()),
            title: comp.title.clone().into(),
            subtitle: format!("Hạng TB {} · Top 4 {}", avg_place(comp.stats.avg_place), pct(comp.stats.top4)).into(),
            name_key: SearchKey::new([comp.title.as_str()]),
            // Same keys as the comps page (title, units, carry items, traits): "kayle guinsoo" works.
            full_key: comp_search_key(s, comp),
            comp_meta: Some((comp.tier, comp.trend)),
        });
    }
    for (id, unit) in s.champion_pool() {
        let traits: Vec<String> = unit.traits.iter().map(|t| s.trait_name(t)).collect();
        out.push(Entry {
            group: Group::Unit,
            target: NavTarget::Unit(id.to_string()),
            icon: EntryIcon::Game(IconKind::Champion, id.to_string()),
            title: unit.name.clone().into(),
            subtitle: format!("{} vàng · {}", unit.cost, traits.join(", ")).into(),
            name_key: SearchKey::new([unit.name.as_str()]),
            full_key: SearchKey::new(std::iter::once(unit.name.as_str()).chain(traits.iter().map(String::as_str))),
            comp_meta: None,
        });
    }
    let mut item_ids: Vec<&String> = s.items.iter().filter(|(_, i)| i.kind != ItemKind::Other && !i.name.is_empty()).map(|(id, _)| id).collect();
    item_ids.sort_by_key(|id| (s.item_name(id), id.as_str()));
    for id in item_ids {
        let item = &s.items[id];
        let components: Vec<String> = item.recipe.iter().map(|c| s.item_name(c)).collect();
        let kind = match item.kind {
            ItemKind::Component => "Mảnh ghép",
            ItemKind::Emblem => "Ấn",
            ItemKind::Artifact => "Tạo Tác",
            ItemKind::Radiant => "Ánh Sáng",
            _ => "Trang bị",
        };
        let head = if components.is_empty() { kind.to_string() } else { components.join(" + ") };
        // Components are searchable too ("xẻng cung" finds Spatula + Bow results).
        out.push(Entry {
            group: Group::Item,
            target: NavTarget::Item(id.clone()),
            icon: EntryIcon::Game(IconKind::Item, id.clone()),
            title: item.name.clone().into(),
            subtitle: with_desc(head, &item.desc).into(),
            name_key: SearchKey::new([item.name.as_str()]),
            full_key: SearchKey::new(std::iter::once(item.name.as_str()).chain(components.iter().map(String::as_str))),
            comp_meta: None,
        });
    }
    let mut trait_ids: Vec<&String> = s.traits.iter().filter(|(_, t)| !t.name.is_empty()).map(|(id, _)| id).collect();
    trait_ids.sort_by_key(|id| (s.trait_name(id), id.as_str()));
    for id in trait_ids {
        let t = &s.traits[id];
        let subtitle = if t.effects.is_empty() {
            let head = if t.breakpoints.is_empty() { "Tộc / Hệ".to_string() } else { t.breakpoints.iter().map(u32::to_string).collect::<Vec<_>>().join("/") };
            with_desc(head, &t.desc)
        } else {
            t.effects.iter().map(|(n, text)| format!("({n}) {text}")).collect::<Vec<_>>().join(" · ")
        };
        out.push(Entry {
            group: Group::Trait,
            target: NavTarget::Trait(id.clone()),
            icon: EntryIcon::Game(IconKind::Trait, id.clone()),
            title: t.name.clone().into(),
            subtitle: subtitle.into(),
            name_key: SearchKey::new([t.name.as_str()]),
            full_key: SearchKey::new([t.name.as_str()]),
            comp_meta: None,
        });
    }
    let mut augment_ids: Vec<&String> = s.augments.iter().filter(|(_, a)| !a.name.is_empty()).map(|(id, _)| id).collect();
    augment_ids.sort_by_key(|id| (s.augment_name(id), id.as_str()));
    for id in augment_ids {
        let a = &s.augments[id];
        out.push(Entry {
            group: Group::Augment,
            target: NavTarget::Augment(id.clone()),
            icon: EntryIcon::Game(IconKind::Augment, id.clone()),
            title: a.name.clone().into(),
            subtitle: with_desc(rarity_label(&a.rarity), &a.desc).into(),
            name_key: SearchKey::new([a.name.as_str()]),
            full_key: SearchKey::new([a.name.as_str()]),
            comp_meta: None,
        });
    }
    out
}

impl CommandPalette {
    /// Pre-fills the search (dev screenshots via `TFT_PALETTE_QUERY`); filters like typing would.
    pub fn set_query(&mut self, query: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.input.update(cx, |input, cx| input.set_value(query.to_string(), window, cx));
        self.refilter(&normalize(query));
        cx.notify();
    }

    pub fn new(snapshot: Rc<MetaSnapshot>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Tìm nhanh: đội hình, tướng, trang bị, tộc hệ, lõi… (vd: kayle guinsoo, xẻng cung)"));
        let subscription = cx.subscribe(&input, |this, input, event: &InputEvent, cx| match event {
            InputEvent::Change => {
                let query = normalize(&input.read(cx).value());
                this.refilter(&query);
                cx.notify();
            }
            InputEvent::PressEnter { .. } => this.choose(cx),
            _ => {}
        });
        let entries = build_index(&snapshot);
        let mut this = Self { snapshot, input, entries, results: Vec::new(), rows: Vec::new(), active: 0, scroll: ScrollHandle::new(), _subscription: subscription };
        this.refilter("");
        let handle = this.input.read(cx).focus_handle(cx);
        handle.focus(window, cx);
        this
    }

    /// Recomputes `results` / `rows` for an already-normalized query and resets the active row.
    fn refilter(&mut self, query: &str) {
        let mut picked: Vec<usize> = if query.is_empty() {
            let pages = self.entries.iter().enumerate().filter(|(_, e)| e.group == Group::Page).map(|(i, _)| i);
            let comps = self.entries.iter().enumerate().filter(|(_, e)| e.group == Group::Comp).map(|(i, _)| i).take(EMPTY_QUERY_COMPS);
            pages.chain(comps).collect()
        } else {
            let mut scored: Vec<(u32, Group, usize)> = self
                .entries
                .iter()
                .enumerate()
                .filter(|(_, e)| e.full_key.matches(query))
                .map(|(i, e)| (e.name_key.score(query) * 2 + e.full_key.score(query), e.group, i))
                .collect();
            scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
            scored.truncate(MAX_RESULTS);
            scored.into_iter().map(|(_, _, i)| i).collect()
        };
        // Group into sections, ordered by each group's best result (empty query: pages, then comps).
        let mut order: Vec<Group> = Vec::new();
        for &i in &picked {
            let g = self.entries[i].group;
            if !order.contains(&g) {
                order.push(g);
            }
        }
        let entries = &self.entries;
        picked = order.iter().flat_map(|g| picked.iter().copied().filter(move |&i| entries[i].group == *g)).collect();
        self.rows.clear();
        let mut last = None;
        for (pos, &i) in picked.iter().enumerate() {
            let g = self.entries[i].group;
            if last != Some(g) {
                self.rows.push(Row::Header(g.label()));
                last = Some(g);
            }
            self.rows.push(Row::Result(pos));
        }
        self.results = picked;
        self.active = 0;
        self.scroll.scroll_to_item(0);
    }

    fn row_index_of(&self, pos: usize) -> usize {
        self.rows.iter().position(|r| matches!(r, Row::Result(p) if *p == pos)).unwrap_or(0)
    }

    /// Moves the active row (wraps) and keeps it in view; the section header stays visible at the top.
    fn move_active(&mut self, delta: isize, cx: &mut Context<Self>) {
        let n = self.results.len() as isize;
        if n == 0 {
            return;
        }
        self.active = (self.active as isize + delta).rem_euclid(n) as usize;
        let ix = self.row_index_of(self.active);
        let first_in_group = ix > 0 && matches!(self.rows[ix - 1], Row::Header(_));
        self.scroll.scroll_to_item(if first_in_group { ix - 1 } else { ix });
        cx.notify();
    }

    fn choose(&mut self, cx: &mut Context<Self>) {
        if let Some(&i) = self.results.get(self.active) {
            navigate(self.entries[i].target.clone(), cx);
            cx.emit(DismissEvent);
        }
    }

    fn render_row(&self, pos: usize, cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        let entry = &self.entries[self.results[pos]];
        let icon = match &entry.icon {
            EntryIcon::Game(kind, id) => game_icon(&self.snapshot, *kind, id, 30., cx),
            EntryIcon::Glyph(name) => div()
                .flex()
                .flex_none()
                .size(px(30.))
                .items_center()
                .justify_center()
                .rounded(px(radius::MD))
                .bg(tk.fill_secondary)
                .text_color(tk.text_secondary)
                .child(Icon::from(AppIcon(name)).size(px(16.))),
        };
        div()
            .id(("palette-row", pos))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .h(px(ROW_H))
            .px(px(10.))
            .rounded(px(radius::MD))
            .cursor_pointer()
            .when(pos == self.active, |d| d.bg(tk.selected))
            .child(icon)
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .child(div().truncate().text_size(px(text_size::body())).font_weight(FontWeight::MEDIUM).text_color(tk.text).child(entry.title.clone()))
                    .child(div().truncate().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(entry.subtitle.clone())),
            )
            .when_some(entry.comp_meta, |d, (tier, trend)| {
                let trend = trend.filter(|t| t.abs() >= TREND_EPSILON).map(|t| if t < 0. { ("▲", tk.success) } else { ("▼", tk.danger) });
                d.child(
                    h_flex()
                        .flex_none()
                        .items_center()
                        .gap(px(4.))
                        .child(tier_badge(tier, 20.))
                        .when_some(trend, |d, (glyph, color)| d.child(div().text_size(px(text_size::caption())).text_color(color).child(glyph))),
                )
            })
            .child(div().flex_none().w(px(58.)).text_right().text_size(px(text_size::micro())).text_color(tk.text_tertiary).child(entry.group.label()))
            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                if this.active != pos {
                    this.active = pos;
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.active = pos;
                this.choose(cx);
            }))
    }
}

impl EventEmitter<DismissEvent> for CommandPalette {}

impl Render for CommandPalette {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let list_rows: Vec<AnyElement> = self
            .rows
            .iter()
            .map(|row| match row {
                Row::Header(label) => div()
                    .flex_none()
                    .px(px(10.))
                    .pt(px(8.))
                    .pb(px(2.))
                    .text_size(px(text_size::micro()))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tk.text_tertiary)
                    .child(*label)
                    .into_any_element(),
                Row::Result(pos) => self.render_row(*pos, cx).into_any_element(),
            })
            .collect();
        let empty = self.results.is_empty();
        v_flex()
            .w(px(CARD_W))
            .max_h(px(CARD_MAX_H))
            .overflow_hidden()
            .rounded(px(radius::LG))
            .border_1()
            .border_color(tk.border)
            .bg(tk.surface_raised)
            // Capture phase + stop_propagation: Up/Down/Esc never reach the input's own cursor / escape actions.
            .capture_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                let k = &ev.keystroke;
                if k.modifiers.control || k.modifiers.alt || k.modifiers.platform {
                    return;
                }
                match k.key.as_str() {
                    "down" => this.move_active(1, cx),
                    "up" => this.move_active(-1, cx),
                    "escape" => cx.emit(DismissEvent),
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .on_mouse_down_out(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)))
            .child(
                h_flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.))
                    .h(px(48.))
                    .px(px(14.))
                    .border_b_1()
                    .border_color(tk.divider)
                    .child(div().flex_none().text_color(tk.text_secondary).child(Icon::from(AppIcon("search")).size(px(16.))))
                    .child(div().flex_1().min_w_0().child(Input::new(&self.input).appearance(false).h(px(32.)))),
            )
            .child(
                // Non-scrolling parent carries the scrollbar so the thumb stays put while rows scroll.
                div()
                    .relative()
                    .flex_none()
                    .child(
                        v_flex()
                            .id("palette-list")
                            .max_h(px(LIST_MAX_H))
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .p(px(6.))
                            .children(list_rows)
                            .when(empty, |d| d.child(div().flex_none().p(px(16.)).text_size(px(text_size::body())).text_color(tk.text_secondary).child("Không tìm thấy kết quả."))),
                    )
                    .vertical_scrollbar(&self.scroll),
            )
            .child(
                h_flex()
                    .flex_none()
                    .items_center()
                    .h(px(30.))
                    .px(px(14.))
                    .border_t_1()
                    .border_color(tk.divider)
                    .text_size(px(text_size::micro()))
                    .text_color(tk.text_tertiary)
                    .child("↑↓ chọn · Enter mở · Esc đóng"),
            )
    }
}
