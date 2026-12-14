//! One card per condition, like MetaTFT's filter cards: icon, name, a "Có / Không" switch, remove,
//! and the condition's own steps (stars + items of a unit, copies + holder of an item, breakpoint of
//! a trait, player level). Dashed cards suggest the units played most with the current query.

use super::super::ExplorerScreen;
use super::explorer_actions::Cond;
use super::explorer_filter_search::LEVELS;
use crate::comp_view_parts::trait_unit_count;
use crate::design_tokens::{radius, text_size, tokens};
use crate::game_icons::{IconKind, game_icon};
use crate::ui::ui_button::button_icon;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::metatft_explorer_query::{ItemCond, TraitCond, UnitCond};

/// Suggested units shown after the cards.
const SUGGESTIONS: usize = 3;

impl ExplorerScreen {
    /// A labelled row of small steps; the steps the condition accepts are highlighted.
    fn steps(&self, id: &str, label: &'static str, tip: &'static str, steps: Vec<(u8, String, bool)>, cx: &mut Context<Self>, set: impl Fn(&mut Self, u8) + Clone + 'static) -> Div {
        let tk = tokens(cx);
        h_flex().items_center().gap(px(3.)).child(div().mr(px(3.)).text_size(px(text_size::micro())).text_color(tk.text_secondary).child(label)).children(steps.into_iter().map(
            |(value, text, on)| {
                let set = set.clone();
                div()
                    .id(SharedString::from(format!("{id}-{label}-{value}")))
                    .flex()
                    .items_center()
                    .justify_center()
                    .min_w(px(20.))
                    .h(px(20.))
                    .px(px(4.))
                    .rounded(px(4.))
                    .cursor_pointer()
                    .text_size(px(text_size::micro()))
                    .font_weight(if on { FontWeight::BOLD } else { FontWeight::NORMAL })
                    .bg(if on { tk.selected } else { transparent_black() })
                    .text_color(if on { tk.accent_text } else { tk.text_secondary })
                    .hover(|s| s.text_color(tk.text))
                    .child(text)
                    .tooltip(move |window, cx| Tooltip::new(tip).build(window, cx))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        set(this, value);
                        this.query_changed(cx);
                    }))
            },
        ))
    }

    fn card(&self, cond: Cond, icon: Option<Div>, name: String, excluded: Option<bool>, controls: Vec<Div>, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let id = format!("ex-card-{cond:?}");
        // MetaTFT's on/off pill: green = must be on the board, red = must not.
        let switch = excluded.map(|excluded| {
            let (text, color) = if excluded { ("Không có", tk.danger) } else { ("Có", tk.success) };
            div()
                .id(SharedString::from(format!("{id}-switch")))
                .flex_none()
                .px(px(7.))
                .py(px(2.))
                .rounded_full()
                .border_1()
                .border_color(color)
                .bg(color.opacity(0.18))
                .text_size(px(text_size::micro()))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(color)
                .cursor_pointer()
                .child(text)
                .tooltip(move |window, cx| Tooltip::new(if excluded { "Bấm để đổi thành: có" } else { "Bấm để đổi thành: không có" }).build(window, cx))
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_excluded(cond, cx)))
        });
        let remove = div()
            .id(SharedString::from(format!("{id}-remove")))
            .flex_none()
            .p(px(3.))
            .cursor_pointer()
            .text_color(tk.danger)
            .child(button_icon("x", 13.))
            .tooltip(|window, cx| Tooltip::new("Bỏ điều kiện này").build(window, cx))
            .on_click(cx.listener(move |this, _, _, cx| this.remove(cond, cx)));
        v_flex()
            .flex_none()
            .min_w(px(210.))
            .gap(px(8.))
            .p(px(10.))
            .rounded(px(radius::MD))
            .border_1()
            .border_color(if excluded == Some(true) { tk.danger } else { tk.border_strong })
            .bg(tk.fill_secondary)
            .child(
                h_flex()
                    .items_center()
                    .gap(px(8.))
                    .children(icon)
                    .child(div().flex_1().min_w_0().max_w(px(200.)).truncate().text_size(px(text_size::body())).font_weight(FontWeight::MEDIUM).child(name))
                    .children(switch)
                    .child(remove),
            )
            .child(h_flex().items_center().flex_wrap().gap(px(12.)).children(controls))
    }

    fn unit_card(&self, i: usize, u: &UnitCond, snapshot: &MetaSnapshot, cx: &mut Context<Self>) -> Div {
        let stars = (1..=3u8).map(|s| (s, format!("{s}★"), if u.exact_star { s == u.min_star } else { s >= u.min_star })).collect();
        let items = (0..=3u8).map(|n| (n, n.to_string(), u.items.is_none_or(|min| if min == 0 { n == 0 } else { n >= min }))).collect();
        let controls = vec![
            self.steps(&format!("ex-unit-{i}"), "Sao", "Bấm: từ mức sao này trở lên. Bấm lần nữa: đúng mức sao này", stars, cx, move |this, s| {
                let Some(u) = this.query.units.get_mut(i) else { return };
                u.exact_star = u.min_star == s && !u.exact_star;
                u.min_star = s;
            }),
            self.steps(&format!("ex-unit-{i}"), "Đồ", "Số trang bị: 0 = không cầm đồ, 1-3 = ít nhất. Bấm lần nữa: bao nhiêu cũng được", items, cx, move |this, n| {
                let Some(u) = this.query.units.get_mut(i) else { return };
                u.items = (u.items != Some(n)).then_some(n);
            }),
        ];
        self.card(Cond::Unit(i), Some(game_icon(snapshot, IconKind::Champion, &u.id, 36., cx)), snapshot.unit_name(&u.id), Some(u.excluded), controls, cx)
    }

    fn item_card(&self, i: usize, it: &ItemCond, snapshot: &MetaSnapshot, cx: &mut Context<Self>) -> Div {
        let copies = (1..=3u8).map(|n| (n, format!("{n}+"), n == it.count)).collect();
        let mut controls = vec![self.steps(&format!("ex-item-{i}"), "Số lượng", "Ít nhất bấy nhiêu món", copies, cx, move |this, n| {
            if let Some(it) = this.query.items.get_mut(i) {
                it.count = n;
            }
        })];
        // Holder: anyone, or one of the query's units.
        let mut holders: Vec<String> = self.query.units.iter().filter(|u| !u.excluded).map(|u| u.id.clone()).collect();
        // A saved filter set may pin an item on a unit that has no card of its own.
        holders.extend(it.on_unit.iter().filter(|u| !self.query.units.iter().any(|q| !q.excluded && &q.id == *u)).cloned());
        if !holders.is_empty() {
            let steps = std::iter::once((0, "bất kỳ".to_string(), it.on_unit.is_none()))
                .chain(holders.iter().enumerate().map(|(n, u)| (n as u8 + 1, snapshot.unit_name(u), it.on_unit.as_deref() == Some(u))))
                .collect();
            controls.push(self.steps(&format!("ex-item-{i}"), "Trên", "Tướng cầm trang bị này", steps, cx, move |this, n| {
                let holder = (n as usize).checked_sub(1).and_then(|n| holders.get(n).cloned());
                this.set_item_holder(i, holder);
            }));
        }
        self.card(Cond::Item(i), Some(game_icon(snapshot, IconKind::Item, &it.item, 36., cx)), snapshot.item_name(&it.item), Some(it.excluded), controls, cx)
    }

    fn trait_card(&self, i: usize, t: &TraitCond, snapshot: &MetaSnapshot, cx: &mut Context<Self>) -> Div {
        let tiers = snapshot.traits.get(&t.id).map_or(t.max_tier, |info| info.breakpoints.len() as u8).max(1);
        let steps = (1..=tiers).map(|tier| (tier, trait_unit_count(snapshot, &t.id, tier).to_string(), (t.min_tier..=t.max_tier).contains(&tier))).collect();
        let controls = vec![self.steps(&format!("ex-trait-{i}"), "Mốc", "Bấm: từ mốc này trở lên. Bấm lần nữa: đúng mốc này", steps, cx, move |this, tier| {
            let Some(t) = this.query.traits.get_mut(i) else { return };
            let exact = t.min_tier == tier && t.max_tier != tier;
            (t.min_tier, t.max_tier) = (tier, if exact { tier } else { tiers });
        })];
        self.card(Cond::Trait(i), Some(game_icon(snapshot, IconKind::Trait, &t.id, 36., cx)), snapshot.trait_name(&t.id), Some(t.excluded), controls, cx)
    }

    pub(crate) fn render_filter_cards(&self, snapshot: &MetaSnapshot, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let q = &self.query;
        let mut cards: Vec<Div> = Vec::new();
        cards.extend(q.units.iter().enumerate().map(|(i, u)| self.unit_card(i, u, snapshot, cx)));
        cards.extend(q.traits.iter().enumerate().map(|(i, t)| self.trait_card(i, t, snapshot, cx)));
        cards.extend(q.items.iter().enumerate().map(|(i, it)| self.item_card(i, it, snapshot, cx)));
        if let Some(level) = q.level {
            let steps = LEVELS.map(|l| (l, l.to_string(), l == level)).collect();
            let controls = vec![self.steps("ex-level", "Cấp", "Cấp người chơi cuối trận", steps, cx, |this, l| this.query.level = Some(l))];
            cards.push(self.card(Cond::Level, None, "Cấp người chơi".into(), None, controls, cx));
        }
        cards.into_iter().map(IntoElement::into_any_element).chain(self.render_suggestions(snapshot, cx)).collect()
    }

    /// The units played most on the query's boards; a click adds one.
    fn render_suggestions(&self, snapshot: &MetaSnapshot, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let tk = tokens(cx);
        let Some(view) = self.view.as_ref().filter(|_| !self.query.is_empty()) else { return Vec::new() };
        let mut units: Vec<_> = view.result.units.iter().filter(|r| snapshot.units.contains_key(&r.id) && !self.query.has_unit(&r.id)).collect();
        units.sort_by_key(|r| std::cmp::Reverse(r.stats.games));
        let suggest = |id: &str, cx: &mut Context<Self>| {
            let pick = id.to_string();
            h_flex()
                .id(SharedString::from(format!("ex-suggest-{id}")))
                .flex_none()
                .items_center()
                .gap(px(8.))
                .min_w(px(160.))
                .p(px(10.))
                .rounded(px(radius::MD))
                .border_1()
                .border_dashed()
                .border_color(tk.border_strong)
                .opacity(0.6)
                .hover(|s| s.opacity(1.))
                .cursor_pointer()
                .child(game_icon(snapshot, IconKind::Champion, id, 36., cx))
                .child(v_flex().child(div().text_size(px(text_size::body())).child(snapshot.unit_name(id))).child(div().text_size(px(text_size::micro())).text_color(tk.success).child("Gợi ý")))
                .on_click(cx.listener(move |this, _, _, cx| this.add_unit(&pick, 1, cx)))
                .into_any_element()
        };
        units.into_iter().take(SUGGESTIONS).map(|r| suggest(&r.id, cx)).collect()
    }
}
