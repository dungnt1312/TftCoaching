//! The picker under the query bar: a searchable icon list of units / items / traits (accent
//! insensitive), plus the option row each kind needs (min star, "on which unit", min tier) or the
//! level buttons. Picking adds the condition and closes the picker.

use gpui_kit::component::scroll::ScrollableElement as _;
use super::super::ExplorerScreen;
use crate::comp_view_parts::{cost_color, search_box};
use crate::design_tokens::{radius, text_size, tokens};
use crate::game_icons::{IconKind, game_icon};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, ui_button};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::meta_snapshot::{ItemKind, MetaSnapshot};
use tft_core::text_search::SearchKey;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PickerKind {
    Unit,
    Item,
    Trait,
    Level,
}

/// One selectable entry (id = snapshot key).
pub struct Cand {
    id: String,
    name: String,
    key: SearchKey,
    /// Cost border colour for units.
    cost: u8,
}

pub struct PickerState {
    pub kind: PickerKind,
    cands: Vec<Cand>,
    /// Normalized search text.
    pub query: String,
    /// Unit picker: minimum star (1..=3).
    pub star: u8,
    /// Trait picker: minimum breakpoint index (1-based).
    pub tier: u8,
    /// Item picker: unit that must hold the item.
    pub on_unit: Option<String>,
}

impl PickerState {
    pub fn new(kind: PickerKind, snapshot: &MetaSnapshot, first_unit: Option<&str>) -> Self {
        let mut cands: Vec<Cand> = match kind {
            PickerKind::Unit => snapshot.champion_pool().into_iter().map(|(id, u)| cand(id, &u.name, u.cost)).collect(),
            PickerKind::Item => [ItemKind::Completed, ItemKind::Emblem, ItemKind::Radiant, ItemKind::Artifact, ItemKind::Component]
                .into_iter()
                .flat_map(|k| snapshot.items_of_kind(k))
                .map(|id| cand(id, &snapshot.item_name(id), 0))
                .collect(),
            PickerKind::Trait => {
                let mut v: Vec<Cand> =
                    snapshot.traits.iter().filter(|(_, t)| !t.breakpoints.is_empty()).map(|(id, t)| cand(id, &t.name, 0)).collect();
                v.sort_by(|a, b| a.name.cmp(&b.name));
                v
            }
            PickerKind::Level => Vec::new(),
        };
        cands.shrink_to_fit();
        Self { kind, cands, query: String::new(), star: 1, tier: 1, on_unit: first_unit.map(str::to_string) }
    }

    fn matches(&self) -> impl Iterator<Item = &Cand> {
        self.cands.iter().filter(|c| c.key.matches(&self.query))
    }

    /// First entry of the filtered list (Enter in the search box).
    pub fn first_match(&self) -> Option<String> {
        self.matches().next().map(|c| c.id.clone())
    }
}

fn cand(id: &str, name: &str, cost: u8) -> Cand {
    Cand { id: id.to_string(), name: name.to_string(), key: SearchKey::new([name]), cost }
}

/// Entries shown at once; typing narrows the list.
const MAX_SHOWN: usize = 90;

impl ExplorerScreen {
    pub(crate) fn open_picker(&mut self, kind: PickerKind, window: &mut Window, cx: &mut Context<Self>) {
        let Some(snapshot) = self.snapshot.clone() else { return };
        let first = self.query.units.first().map(|u| u.id.as_str());
        self.picker = Some(PickerState::new(kind, &snapshot, first));
        self.search.update(cx, |input, cx| input.set_value("", window, cx));
        if kind != PickerKind::Level {
            self.search.read(cx).focus_handle(cx).focus(window, cx);
        }
        cx.notify();
    }

    /// A candidate was chosen (click or Enter): add it with the picker's options.
    pub(crate) fn pick(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(p) = &self.picker else { return };
        let (kind, star, tier, on_unit) = (p.kind, p.star, p.tier, p.on_unit.clone());
        match kind {
            PickerKind::Unit => self.add_unit(id, star, cx),
            PickerKind::Item => self.add_item(id, on_unit.as_deref(), cx),
            PickerKind::Trait => {
                let tiers = self.snapshot.as_ref().and_then(|s| s.traits.get(id)).map(|t| t.breakpoints.len() as u8).unwrap_or(1).max(1);
                self.add_trait(id, tier.min(tiers), tiers, cx);
            }
            PickerKind::Level => {}
        }
    }

    fn option_button(&self, id: String, label: String, active: bool, cx: &mut Context<Self>, on_click: impl Fn(&mut Self, &mut Context<Self>) + 'static) -> Stateful<Div> {
        let variant = if active { ButtonVariant::Selected } else { ButtonVariant::Secondary };
        ui_button(SharedString::from(id), variant, ButtonSize::Sm, false, false, cx).child(label).on_click(cx.listener(move |this, _, _, cx| {
            on_click(this, cx);
            cx.notify();
        }))
    }

    pub(crate) fn render_picker(&self, snapshot: &MetaSnapshot, cx: &mut Context<Self>) -> Option<Div> {
        let p = self.picker.as_ref()?;
        let tk = tokens(cx);
        let label = |t: &str| div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(t.to_string());
        let mut options = h_flex().items_center().flex_wrap().gap(px(6.));
        match p.kind {
            PickerKind::Unit => {
                options = options.child(label("Sao tối thiểu:"));
                for s in 1..=3u8 {
                    options = options.child(self.option_button(format!("ex-star-{s}"), format!("{}+", "★".repeat(s as usize)), p.star == s, cx, move |t, _| {
                        if let Some(p) = &mut t.picker { p.star = s }
                    }));
                }
            }
            PickerKind::Trait => {
                options = options.child(label("Mốc tối thiểu:"));
                for n in 1..=4u8 {
                    options = options.child(self.option_button(format!("ex-tier-{n}"), format!("Mốc {n}+"), p.tier == n, cx, move |t, _| {
                        if let Some(p) = &mut t.picker { p.tier = n }
                    }));
                }
            }
            PickerKind::Item => {
                options = options.child(label("Trên tướng:")).child(self.option_button("ex-on-any".into(), "Bất kỳ".into(), p.on_unit.is_none(), cx, |t, _| {
                    if let Some(p) = &mut t.picker { p.on_unit = None }
                }));
                for u in &self.query.units {
                    let id = u.id.clone();
                    let active = p.on_unit.as_deref() == Some(id.as_str());
                    options = options.child(self.option_button(format!("ex-on-{id}"), snapshot.unit_name(&id), active, cx, move |t, _| {
                        if let Some(p) = &mut t.picker { p.on_unit = Some(id.clone()) }
                    }));
                }
            }
            PickerKind::Level => {
                options = options.child(label("Cấp người chơi:"));
                for lv in 5..=10u8 {
                    let active = self.query.level == Some(lv);
                    options = options.child(self.option_button(format!("ex-level-{lv}"), lv.to_string(), active, cx, move |t, cx| t.set_level(Some(lv), cx)));
                }
            }
        }
        let shown: Vec<AnyElement> = p.matches().take(MAX_SHOWN).map(|c| self.render_cand(snapshot, p.kind, c, cx).into_any_element()).collect();
        let empty = shown.is_empty() && p.kind != PickerKind::Level;
        Some(
            v_flex()
                .gap(px(8.))
                .p(px(10.))
                .rounded(px(radius::LG))
                .border_1()
                .border_color(tk.border)
                .bg(tk.surface_subtle)
                .child(
                    h_flex()
                        .items_center()
                        .gap(px(10.))
                        .when(p.kind != PickerKind::Level, |d| d.child(search_box(&self.search, Some(260.), cx)))
                        .child(options)
                        .child(div().ml_auto().child(self.option_button("ex-picker-close".into(), "Đóng".into(), false, cx, |t, _| t.picker = None))),
                )
                .when(p.kind != PickerKind::Level, |d| {
                    d.child(h_flex().id("explorer-picker-list").flex_wrap().gap(px(6.)).max_h(px(250.)).overflow_y_scrollbar().children(shown))
                })
                .when(empty, |d| d.child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child("Không có kết quả khớp.")))
                .when(p.kind == PickerKind::Unit, |d| {
                    d.child(div().text_size(px(text_size::micro())).text_color(tk.text_secondary).child("Bấm vào ô để thêm. Enter chọn kết quả đầu tiên."))
                }),
        )
    }

    fn render_cand(&self, snapshot: &MetaSnapshot, kind: PickerKind, c: &Cand, cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        let (icon_kind, size) = match kind {
            PickerKind::Unit => (IconKind::Champion, 28.),
            PickerKind::Item => (IconKind::Item, 26.),
            _ => (IconKind::Trait, 26.),
        };
        let id = c.id.clone();
        h_flex()
            .id(SharedString::from(format!("explorer-cand-{}", c.id)))
            .items_center()
            .gap(px(6.))
            .pl(px(4.))
            .pr(px(8.))
            .py(px(3.))
            .rounded(px(radius::MD))
            .border_1()
            .border_color(tk.border)
            .cursor_pointer()
            .hover(|s| s.bg(tk.hover))
            .child(game_icon(snapshot, icon_kind, &c.id, size, cx))
            .child(div().text_size(px(text_size::caption())).text_color(if c.cost > 0 { cost_color(c.cost) } else { tk.text }).child(c.name.clone()))
            .on_click(cx.listener(move |this, _, _, cx| this.pick(&id, cx)))
    }
}
