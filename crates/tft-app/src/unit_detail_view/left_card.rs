//! Left column of the champion detail view: portrait card (name, role, traits, cost), the
//! "Kỹ năng | Chỉ số" tabs, the unlock box, then the stat cards from `left_stats_cards`.

use super::widgets::{card, muted};
use super::{AbilityTab, LEFT_W, UnitDetailView};
use crate::app_navigation::NavTarget;
use crate::comp_view_parts::{cost_color, link};
use crate::design_tokens::{text_size, tokens};
use crate::entity_hover_card::{base_stat_cells, unlock_block};
use crate::game_icons::{IconKind, game_icon};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use tft_core::meta_snapshot::{MetaSnapshot, UnitInfo};
use tft_core::unit_detail_stats::UnitDetailData;

impl UnitDetailView {
    pub(super) fn left_column(&self, snapshot: &MetaSnapshot, data: Option<&UnitDetailData>, cx: &mut Context<Self>) -> Div {
        let unit = snapshot.units.get(&self.unit);
        v_flex()
            .w(px(LEFT_W))
            .flex_none()
            .gap(px(12.))
            .child(self.profile_card(snapshot, unit, cx))
            .child(self.stat_cards(snapshot, data, cx))
    }

    fn profile_card(&self, snapshot: &MetaSnapshot, unit: Option<&UnitInfo>, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let id = self.unit.as_str();
        let cost = snapshot.unit_cost(id);
        let traits: &[String] = unit.map_or(&[], |u| u.traits.as_slice());
        let role = unit.map(|u| u.role.as_str()).filter(|r| !r.is_empty());
        let header = h_flex()
            .items_center()
            .gap(px(12.))
            .child(game_icon(snapshot, IconKind::Champion, id, 72., cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(3.))
                    .child(div().text_size(px(text_size::title())).font_weight(FontWeight::BOLD).child(snapshot.unit_name(id)))
                    .children(role.map(|r| div().text_size(px(text_size::caption())).text_color(tk.accent_text).child(r.to_string())))
                    .child(div().text_size(px(text_size::caption())).font_weight(FontWeight::SEMIBOLD).text_color(cost_color(cost)).child(format!("{cost} vàng"))),
            );
        let trait_rows = v_flex().gap(px(4.)).children(traits.iter().map(|t| {
            link(
                SharedString::from(format!("ud-trait-{t}")),
                NavTarget::Trait(t.clone()),
                h_flex().items_center().gap(px(6.)).child(game_icon(snapshot, IconKind::Trait, t, 20., cx)).child(div().text_size(px(text_size::body())).child(snapshot.trait_name(t))),
            )
        }));
        let tabs = h_flex()
            .gap(px(4.))
            .justify_center()
            .border_b_1()
            .border_color(tk.divider)
            .child(self.ability_tab_button("ud-tab-ability", "Kỹ năng", AbilityTab::Ability, cx))
            .child(self.ability_tab_button("ud-tab-stats", "Chỉ số", AbilityTab::Stats, cx));
        card(cx)
            .child(header)
            .child(trait_rows)
            .child(tabs)
            .child(match (self.ability_tab, unit) {
                (AbilityTab::Ability, Some(u)) => ability_block(u, cx),
                (AbilityTab::Stats, Some(u)) => stats_block(u, cx),
                _ => muted("Chưa có dữ liệu.", cx),
            })
            .children(unit.and_then(|u| u.unlock.as_ref()).map(|unlock| unlock_block(unlock, cx)))
    }

    fn ability_tab_button(&self, id: &'static str, label: &'static str, tab: AbilityTab, cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        let active = self.ability_tab == tab;
        div()
            .id(id)
            .px(px(14.))
            .py(px(5.))
            .cursor_pointer()
            .text_size(px(text_size::body()))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(if active { tk.text } else { tk.text_secondary })
            .border_b_2()
            .border_color(if active { tk.accent_text } else { transparent_black() })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.ability_tab = tab;
                cx.notify();
            }))
            .child(label)
    }
}

/// Ability name + mana, description with per-star numbers, numeric footer lines.
fn ability_block(unit: &UnitInfo, cx: &App) -> Div {
    let tk = tokens(cx);
    let Some(ability) = &unit.ability else { return muted("Chưa có dữ liệu kỹ năng.", cx) };
    let mana = unit.stats.filter(|s| s.mana > 0.).map(|s| format!("{:.0}/{:.0}", s.initial_mana, s.mana));
    let lines: Vec<&str> = ability.desc.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    // Legend-only footer rows (no numbers) add nothing.
    let footer = ability.footer.iter().filter(|l| l.chars().any(|c| c.is_ascii_digit()));
    v_flex()
        .gap(px(6.))
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .child(div().text_size(px(text_size::body())).font_weight(FontWeight::SEMIBOLD).text_color(tk.accent_text).child(ability.name.clone()))
                .children(mana.map(|m| div().text_size(px(text_size::caption())).text_color(rgb(0x5aa9ff)).child(m))),
        )
        .child(v_flex().gap(px(6.)).text_size(px(text_size::caption())).children(lines.into_iter().map(|l| div().child(l.to_string()))))
        .child(v_flex().gap(px(2.)).text_size(px(text_size::caption())).text_color(tk.text_secondary).children(footer.map(|l| div().child(l.clone()))))
}

/// Base stat grid (1★).
fn stats_block(unit: &UnitInfo, cx: &App) -> Div {
    let Some(stats) = &unit.stats else { return muted("Chưa có dữ liệu chỉ số.", cx) };
    h_flex().flex_wrap().gap_x(px(6.)).gap_y(px(6.)).children(base_stat_cells(stats).into_iter().map(|(label, value)| {
        v_flex().flex_none().w(px(128.)).child(muted(label, cx)).child(div().text_size(px(text_size::body())).font_weight(FontWeight::SEMIBOLD).child(value))
    }))
}
