//! "Tộc hệ & Thống kê": placement per active trait tier, how the comp does in each rank, plus the
//! level distribution and daily trend (`tab_stats_extras`).

use super::detail_widgets::{bar, muted, muted_fixed, section, tip, trait_link, wrap_row};
use super::rank_label;
use crate::format_helpers::{avg_place, fmt_games, pct};
use crate::comp_view_parts::trait_unit_count;
use crate::design_tokens::{radius, text_size, tokens};
use crate::game_icons::{IconKind, game_icon};
use super::comp_detail_view::CompDetailView;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::comp_details::CompDetails;
use tft_core::meta_snapshot::{MetaComp, MetaSnapshot};

const MAX_TRAITS: usize = 10;
/// Trait name column; chips start at the same x on every row.
const TRAIT_NAME_W: f32 = 130.;
/// Avg place tint thresholds (below = good, above = bad).
const GOOD_AVG: f64 = 4.0;
const BAD_AVG: f64 = 4.5;

impl CompDetailView {
    pub(crate) fn render_traits_ranks_tab(&self, snapshot: &MetaSnapshot, comp: &MetaComp, d: &CompDetails, cx: &mut Context<Self>) -> Div {
        v_flex()
            .flex_none()
            .gap(px(16.))
            .children(self.traits_section(snapshot, d, cx))
            .children(self.stats_sections(comp, d, cx))
            .when(d.traits.is_empty() && d.ranks.is_empty() && d.final_levels.is_empty() && d.trends.is_empty(), |r| r.child(muted("Chưa có dữ liệu tộc hệ / rank cho đội hình này.", cx)))
    }

    /// "Tộc / hệ": placement per active tier of each trait (`None` without data).
    pub(crate) fn traits_section(&self, snapshot: &MetaSnapshot, d: &CompDetails, cx: &App) -> Option<Div> {
        let tk = tokens(cx);
        (!d.traits.is_empty()).then(|| {
            section("Tộc / hệ (hạng TB theo số tướng)", cx).children(d.traits.iter().take(MAX_TRAITS).map(|t| {
                h_flex()
                    .flex_none()
                    .gap(px(10.))
                    .items_start()
                    .child(
                        trait_link(
                            "traits-tab",
                            &t.trait_id,
                            h_flex()
                                .w_full()
                                .gap(px(6.))
                                .items_center()
                                .child(game_icon(snapshot, IconKind::Trait, &t.trait_id, 24., cx))
                                .child(div().flex_1().min_w_0().truncate().text_size(px(text_size::caption())).child(snapshot.trait_name(&t.trait_id))),
                        )
                        .w(px(TRAIT_NAME_W)),
                    )
                    .child(wrap_row(6.).flex_1().min_w_0().children(t.levels.iter().filter(|l| l.games >= 1.).map(|l| {
                        let units = trait_unit_count(snapshot, &t.trait_id, l.tier);
                        let tint = if l.avg_place < GOOD_AVG { tk.success } else if l.avg_place > BAD_AVG { tk.danger } else { tk.text };
                        tip(
                            SharedString::from(format!("trait-lvl-{}-{}", t.trait_id, l.tier)),
                            h_flex()
                                .gap(px(5.))
                                .px(px(8.))
                                .py(px(2.))
                                .rounded(px(radius::MD))
                                .bg(tk.fill_secondary)
                                .text_size(px(text_size::micro()))
                                .child(div().text_color(tk.text_secondary).child(format!("{units} tướng")))
                                .child(div().font_weight(FontWeight::SEMIBOLD).text_color(tint).child(avg_place(l.avg_place))),
                            format!("{units} tướng: hạng TB {}, {} trận", avg_place(l.avg_place), fmt_games(l.games)),
                        )
                    })))
            }))
        })
    }

    /// Rank table, level distribution and daily trend ("Số liệu").
    pub(crate) fn stats_sections(&self, comp: &MetaComp, d: &CompDetails, cx: &App) -> Vec<Div> {
        let tk = tokens(cx);
        let mut out = Vec::new();
        if !d.ranks.is_empty() {
            let max_pick = d.ranks.iter().map(|r| r.pick_rate).fold(0., f64::max);
            out.push(section("Theo rank (tỉ lệ chọn · hạng TB)", cx).children(d.ranks.iter().map(|r| {
                h_flex()
                    .flex_none()
                    .gap(px(10.))
                    .items_center()
                    .child(div().flex_none().w(px(96.)).truncate().text_size(px(text_size::caption())).child(rank_label(&r.rank)))
                    .child(bar(if max_pick > 0. { r.pick_rate / max_pick } else { 0. }, 160., tk.accent_text, cx))
                    .child(div().flex_none().w(px(40.)).text_size(px(text_size::caption())).child(pct(r.pick_rate)))
                    .child(muted_fixed(format!("TB {} · {} trận", avg_place(r.avg_place), fmt_games(r.games)), cx))
            })));
        }

        out.extend(self.render_stats_extras(comp, d, cx));
        out
    }
}
