//! Side panels of the team builder: traits (one line each, MetaTFT style — tier-coloured badge,
//! count, name, breakpoints with the reached ones bright; inactive ones dimmed with "count/next"),
//! and compact cards of the meta comps closest to the board (click opens the comp).

use crate::app_navigation::{NavTarget, navigate};
use crate::comp_view_parts::tier_badge;
use crate::design_tokens::{radius, text_size, tokens};
use crate::entity_hover_card::with_card_hint;
use crate::format_helpers::{avg_place, pct};
use crate::game_icons::{IconKind, game_icon};
use crate::screens::builder_screen::BuilderScreen;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::team_builder::ActiveTrait;

pub(crate) const TRAIT_PANEL_W: f32 = 240.;
pub(crate) const SUGGEST_PANEL_W: f32 = 260.;
const ROW_H: f32 = 30.;

/// Bronze / silver / gold / prismatic by how far up its breakpoints the trait is.
fn tier_color(t: &ActiveTrait) -> Hsla {
    let n = t.breakpoints.len().max(1);
    let hex = match (t.tier as usize, n) {
        (0, _) => 0x3a3d45,
        (k, n) if k >= n && n >= 4 => 0xc59cf5,
        (k, n) if k >= n => 0xe6b84d,
        (1, _) => 0xa0715e,
        _ => 0x9fb3c0,
    };
    rgb(hex).into()
}

/// "2 › 4 › 6" with the reached breakpoints bright (active), or "1/2" (inactive).
fn breakpoints(t: &ActiveTrait, cx: &App) -> Div {
    let tk = tokens(cx);
    let row = h_flex().flex_none().gap(px(3.)).text_size(px(text_size::micro()));
    if t.tier == 0 {
        let goal = t.next.or(t.breakpoints.first().copied()).unwrap_or(t.count);
        return row.text_color(tk.text_tertiary).child(format!("{}/{goal}", t.count));
    }
    let mut parts: Vec<Div> = Vec::new();
    for (i, b) in t.breakpoints.iter().enumerate() {
        if i > 0 {
            parts.push(div().text_color(tk.text_tertiary).child("›"));
        }
        let reached = t.count >= *b;
        parts.push(div().text_color(if reached { tk.text } else { tk.text_tertiary }).when(reached, |d| d.font_weight(FontWeight::BOLD)).child(b.to_string()));
    }
    row.children(parts)
}

fn trait_row(s: &MetaSnapshot, t: &ActiveTrait, cx: &App) -> Stateful<Div> {
    let tk = tokens(cx);
    let id = t.id.clone();
    let row = h_flex()
        .id(SharedString::from(format!("planner-trait-{}", t.id)))
        .h(px(ROW_H))
        .flex_none()
        .gap(px(7.))
        .items_center()
        .px(px(5.))
        .rounded(px(radius::MD))
        .cursor_pointer()
        .hover(|d| d.bg(tk.hover))
        .when(t.tier == 0, |d| d.opacity(0.5))
        .on_click(move |_, _, cx| navigate(NavTarget::Trait(id.clone()), cx))
        .child(div().flex_none().p(px(2.)).rounded(px(radius::MD)).bg(tier_color(t)).child(game_icon(s, IconKind::Trait, &t.id, 18., cx)))
        .child(div().flex_none().w(px(14.)).text_size(px(text_size::body())).font_weight(FontWeight::BOLD).child(t.count.to_string()))
        .child(div().flex_1().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap().text_size(px(text_size::caption())).child(s.trait_name(&t.id)))
        .child(breakpoints(t, cx));
    with_card_hint(row, IconKind::Trait, &t.id)
}

impl BuilderScreen {
    /// `height` = the board's height, so the panel lines up with it (scrolls when longer).
    pub(crate) fn render_trait_panel(&self, s: &MetaSnapshot, height: f32, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let tk = tokens(cx);
        v_flex()
            .id("planner-traits")
            .flex_none()
            .w(px(TRAIT_PANEL_W))
            .h(px(height))
            .overflow_y_scrollbar()
            .gap(px(1.))
            .p(px(8.))
            .rounded(px(radius::LG))
            .border_1()
            .border_color(tk.border)
            .bg(tk.surface)
            .child(crate::ui::ui_layout::section_title("Tộc / Hệ", None, cx))
            .children(self.traits.iter().map(|t| trait_row(s, t, cx)))
            .when(self.traits.is_empty(), |d| {
                d.child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child("Thêm tướng để xem tộc/hệ. Ấn trên tướng cũng được tính."))
            })
    }

    fn suggestion_card(&self, s: &MetaSnapshot, i: usize, cx: &App) -> Option<Stateful<Div>> {
        let tk = tokens(cx);
        let g = self.suggestions.get(i)?;
        let comp = s.comps.get(g.comp_index)?;
        let comp_id = comp.id.clone();
        let icon = |u: &String, dim: bool| game_icon(s, IconKind::Champion, u, 22., cx).when(dim, |d| d.opacity(0.3));
        Some(
            v_flex()
                .id(("planner-suggest", i))
                .w(px(SUGGEST_PANEL_W))
                .flex_none()
                .gap(px(5.))
                .p(px(8.))
                .rounded(px(radius::LG))
                .border_1()
                .border_color(if i == 0 { tk.accent_text } else { tk.border })
                .bg(tk.surface)
                .cursor_pointer()
                .hover(|d| d.bg(tk.hover))
                .on_click(move |_, _, cx| navigate(NavTarget::Comp(comp_id.clone()), cx))
                .child(
                    h_flex()
                        .gap(px(6.))
                        .items_center()
                        .child(tier_badge(comp.tier, 16., cx))
                        .child(div().flex_1().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap().text_size(px(text_size::caption())).font_weight(FontWeight::BOLD).child(comp.title.clone()))
                        .child(div().flex_none().text_size(px(text_size::micro())).text_color(tk.accent_text).child(format!("{}/{}", g.matched_units.len(), comp.units.len()))),
                )
                .child(h_flex().flex_wrap().gap(px(2.)).children(g.matched_units.iter().map(|u| icon(u, false))).children(g.missing_units.iter().map(|u| icon(u, true))))
                .child(div().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(format!("Hạng TB {} · Top 4 {}", avg_place(comp.stats.avg_place), pct(comp.stats.top4)))),
        )
    }

    /// `row`: cards side by side (narrow page, under the board) instead of a column beside it.
    pub(crate) fn render_suggestions(&self, s: &MetaSnapshot, row: bool, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let cards: Vec<Stateful<Div>> = (0..self.suggestions.len()).filter_map(|i| self.suggestion_card(s, i, cx)).collect();
        let empty = cards.is_empty();
        let list = if row { h_flex().flex_wrap().gap(px(8.)).children(cards) } else { v_flex().gap(px(8.)).children(cards) };
        v_flex()
            .flex_none()
            .gap(px(6.))
            .child(crate::ui::ui_layout::section_title("Đội hình meta giống nhất", None, cx))
            .child(list)
            .when(empty, |d| d.child(div().w(px(SUGGEST_PANEL_W)).text_size(px(text_size::caption())).text_color(tk.text_secondary).child("Thêm tướng để xem đội hình meta gần nhất.")))
    }
}
