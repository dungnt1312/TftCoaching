//! One list item: the MetaTFT-style row (tier bar + badge, title with levelling / difficulty /
//! lock chips, trait badges + board, four stat columns, MetaTFT-style action icons). Clicking a row opens the
//! comp's "Triển khai" modal; the selected row is highlighted.

use super::ask_ai_prompt::ask_ai_icon_button;
use super::comp_row_parts::{difficulty_chip, grade_color, levelling_chip, pin_icon_button, stat_cell};
use super::comp_row_units::{board_width, row_board};
use super::detail_widgets::{pill, trend_arrow};
use super::hub_row_parts::{deploy_icon_button, lock_badge};
use crate::comp_view_parts::{tier_badge, tier_color};
use crate::design_tokens::{radius, tokens};
use crate::format_helpers::{avg_place, pct};
use crate::screens::comps_screen::CompsScreen;
use gpui_kit::component::{h_flex, v_flex};
use crate::ui::ui_button::button_icon;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;

/// Fixed widths of the left (identity) block and the stat columns.
const TITLE_W: f32 = 196.;
const STAT_W: f32 = 56.;
/// Row action icons: five 24px icon buttons and the gaps between them.
const ACTION_GAP: f32 = 2.;
const ACTIONS_W: f32 = 5. * 24. + 4. * ACTION_GAP;
/// Below this list-area width a two-line row also drops the pick-rate and win-rate columns.
const NARROW_STATS_BELOW: f32 = 900.;
/// Everything on a one-line row except the board: tier bar 4 + padding 24 + identity (TITLE_W + 42)
/// + four stat columns (2 x STAT_W + 2 x (STAT_W + 8)) + actions ACTIONS_W + three 14px gaps.
const ONE_LINE_FIXED_W: f32 = 4. + 24. + TITLE_W + 42. + 4. * STAT_W + 16. + ACTIONS_W + 3. * 14.;

impl CompsScreen {
    /// `area_width` is the measured list width (0 before the first layout pass = assume wide).
    /// A row stays on one line only when its whole board fits next to the identity, stats and
    /// buttons; otherwise it goes two-line (identity + stats + buttons, then the full-width board),
    /// so champions are never clipped.
    pub(crate) fn render_comp_item(&self, snapshot: &MetaSnapshot, index: usize, area_width: f32, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let comp = &snapshot.comps[index];
        let id = comp.id.clone();
        let selected = self.selected.as_deref() == Some(comp.id.as_str());
        let stats = &comp.stats;
        // Widest board in the list: every row switches layout at the same width, so the columns
        // never mix one-line and two-line rows.
        let board_w = board_width(self.row_layouts.iter().map(|l| l.units.len()).max().unwrap_or(0));
        let compact = area_width > 0. && area_width < ONE_LINE_FIXED_W + board_w;
        let narrow_stats = area_width > 0. && area_width < NARROW_STATS_BELOW;

        let identity = h_flex()
            .when(compact, |d| d.flex_1().min_w_0())
            .when(!compact, |d| d.flex_none().w(px(TITLE_W + 42.)))
            .items_center()
            .gap(px(10.))
            .child(tier_badge(comp.tier, 32.))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(4.))
                    .child(
                        h_flex()
                            .gap(px(5.))
                            .items_center()
                            .child(div().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).child(comp.title.clone()))
                            .children(trend_arrow(SharedString::from(format!("trend-{}", comp.id)), comp.trend, cx)),
                    )
                    .child(
                        h_flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(4.))
                            .when_some(comp.levelling.clone(), |d, l| d.child(levelling_chip(&l, cx)))
                            .when_some(comp.difficulty_level, |d, level| d.child(difficulty_chip(level, cx)))
                            .when(comp.situational, |d| d.child(pill("Tình huống", cx)))
                            .children(lock_badge(snapshot, comp, cx)),
                    ),
            );
        let stat_cols = h_flex()
            .flex_none()
            .child(stat_cell("Hạng TB", avg_place(stats.avg_place), Some(grade_color(stats.avg_place, 4.35, 4.6, false, cx)), STAT_W, cx))
            .when(!narrow_stats, |d| d.child(stat_cell("Tỉ lệ chọn", format!("{:.2}", comp.pick_rate), None, STAT_W + 8., cx)))
            .when(!narrow_stats, |d| d.child(stat_cell("Tỉ lệ thắng", pct(stats.win), Some(grade_color(stats.win, 0.12, 0.09, true, cx)), STAT_W + 8., cx)))
            .child(stat_cell("Top 4", pct(stats.top4), None, STAT_W, cx));
        // MetaTFT-style actions: a row of small icons (copy code, import to builder, deploy, ask AI, pin) at the top right; on a
        // one-line row a chevron at the bottom right hints that the row opens the comp.
        let icons = h_flex()
            .flex_none()
            .items_center()
            .gap(px(ACTION_GAP))
            .children(self.board_action_icons(index, &comp.id, cx))
            .child(deploy_icon_button("row", &comp.id, cx))
            .child(ask_ai_icon_button("row", &comp.id, &comp.title, cx))
            .child(pin_icon_button(&comp.id, cx));
        let actions = if compact {
            icons
        } else {
            v_flex()
                .flex_none()
                .self_stretch()
                .w(px(ACTIONS_W))
                .items_end()
                .justify_between()
                .child(icons)
                .child(div().text_color(tk.text_secondary).child(button_icon("chevron-right", 16.)))
        };
        let board = row_board(snapshot, comp, &self.row_layouts[index], compact, cx);

        let header = h_flex()
            .id(SharedString::from(format!("comp-{}", comp.id)))
            .items_stretch()
            .cursor_pointer()
            .hover(|s| s.bg(tk.hover))
            .on_click(cx.listener(move |this, _, window, cx| {
                // Keep the keyboard (Esc / Up / Down / Enter) on the list after a mouse click.
                this.focus_search_quiet(window, cx);
                this.open_comp(id.clone(), cx)
            }))
            .child(div().flex_none().w(px(4.)).bg(tier_color(comp.tier)))
            .child(if compact {
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(8.))
                    .px(px(12.))
                    .py(px(8.))
                    .child(h_flex().items_center().gap(px(12.)).child(identity).child(stat_cols).child(actions))
                    .child(board)
            } else {
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap_x(px(14.))
                    .gap_y(px(8.))
                    .px(px(12.))
                    .py(px(8.))
                    .child(identity)
                    .child(board)
                    .child(stat_cols)
                    .child(actions)
            });
        v_flex()
            .flex_none()
            .overflow_hidden()
            .rounded(px(radius::LG))
            .border_1()
            .border_color(if selected { tk.accent_text } else { tk.border })
            .bg(tk.surface)
            .child(header)
    }
}
