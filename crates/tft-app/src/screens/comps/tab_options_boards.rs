//! Left column of "Tùy Chọn & Bắt Đầu": the board tab strip ("Đầu Trận" + one tab per final level
//! with its share of games) and the boards of the chosen tab in a scrolling list. A row =
//! "Cấp N", champion portraits (cost border, stars above, lock badge, items under carriers,
//! names under) and the big stat on the right, like MetaTFT.

use super::comp_row_parts::grade_color;
use super::detail_widgets::{muted, wrap_row};
use super::tab_options::{BoardView, by_cost, default_view, level_tabs};
use crate::comp_unit_cell::{UnitCellSize, comp_unit_cell};
use crate::comp_view_parts::{hover_card, trait_count_badge};
use crate::design_tokens::{radius, text_size, tokens};
use crate::format_helpers::{avg_place, fmt_games, pct, pct1};
use crate::game_icons::IconKind;
use super::comp_detail_view::CompDetailView;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::comp_details::CompDetails;
use tft_core::meta_snapshot::{MetaComp, MetaSnapshot};

/// Trait badges per board (the biggest tiers first).
const MAX_TRAITS_SHOWN: usize = 5;
/// Early boards listed per level.
const EARLY_PER_LEVEL: usize = 1;

/// Sizes of a board row; 9 champions fit one line in both places.
struct BoardSizes {
    unit: UnitCellSize,
    unit_gap: f32,
    label_w: f32,
    stat_w: f32,
    gap: f32,
}

const MODAL_SIZES: BoardSizes = BoardSizes { unit: UnitCellSize { portrait: 38., item: 13., width: 46. }, unit_gap: 2., label_w: 44., stat_w: 72., gap: 8. };
/// The pinned overlay is as narrow as its strip (`pinned_comps_window::window_width`).
const OVERLAY_SIZES: BoardSizes = BoardSizes { unit: UnitCellSize { portrait: 31., item: 10., width: 35. }, unit_gap: 0., label_w: 40., stat_w: 58., gap: 6. };

/// Share of games next to a level: whole percents, "<1%" for a level hardly anyone ends on.
fn share_label(share: f64) -> String {
    if share < 0.005 { "<1%".into() } else { pct(share) }
}

impl CompDetailView {
    /// One option of the board switch: "Cấp 8 37%" as plain text, softly filled when active.
    fn board_tab(&self, id: String, label: String, share: Option<String>, active: bool, view: BoardView, cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        h_flex()
            .id(SharedString::from(id))
            .flex_none()
            .items_baseline()
            .gap(px(4.))
            .px(px(if self.compact { 5. } else { 10. }))
            .py(px(3.))
            .rounded(px(radius::MD))
            .when(active, |d| d.bg(tk.fill_secondary))
            .cursor_pointer()
            .whitespace_nowrap()
            .text_size(px(text_size::caption()))
            .font_weight(FontWeight::MEDIUM)
            .text_color(if active { tk.text } else { tk.text_secondary })
            .hover(|s| s.text_color(tk.text))
            .child(label)
            .children(share.map(|share| div().text_size(px(text_size::micro())).font_weight(FontWeight::NORMAL).text_color(tk.text_tertiary).child(share)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.board_view = Some(view);
                cx.notify();
            }))
    }

    /// The board tab on screen: the picked one while the data still has it, else the default.
    pub(crate) fn shown_board_view(&self, d: &CompDetails) -> Option<BoardView> {
        let picked = self.board_view.filter(|v| match v {
            BoardView::Early => !d.early.is_empty(),
            BoardView::Level(l) => level_tabs(d).contains(l),
        });
        picked.or_else(|| default_view(d))
    }

    pub(crate) fn render_board_column(&self, snapshot: &MetaSnapshot, comp: &MetaComp, d: &CompDetails, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let Some(current) = self.shown_board_view(d) else {
            return v_flex().child(muted("Chưa có dữ liệu phương án cho đội hình này.", cx));
        };
        let total: f64 = d.final_levels.iter().map(|l| l.games).sum();
        let share = |level: u8| d.final_levels.iter().find(|l| l.level == level).filter(|_| total > 0.).map(|l| share_label(l.games / total));

        let mut strip = h_flex().flex_1().min_w_0().flex_wrap().gap(px(2.));
        if !d.early.is_empty() {
            strip = strip.child(self.board_tab("comp-boards-early".into(), "Đầu Trận".into(), None, current == BoardView::Early, BoardView::Early, cx));
        }
        for level in level_tabs(d) {
            let view = BoardView::Level(level);
            strip = strip.child(self.board_tab(format!("comp-boards-{level}"), format!("Cấp {level}"), share(level), current == view, view, cx));
        }
        let (key, rows): (String, Vec<Div>) = match current {
            BoardView::Early => ("early".into(), self.early_rows(snapshot, comp, d, cx)),
            BoardView::Level(level) => (level.to_string(), self.level_rows(snapshot, comp, d, level, cx)),
        };
        // No inner scroll box: the list takes the height it needs and the modal body (which
        // already scrolls) handles overflow, so there is never a scrollbar with space left over.
        let list = v_flex().id(SharedString::from(format!("comp-board-list-{key}"))).flex_grow(1.).children(rows);
        // What the numbers on the right are, said once instead of on every row.
        let stat_name = match current {
            BoardView::Early if self.compact => "Thắng",
            BoardView::Early => "Thắng vòng",
            BoardView::Level(_) => "Hạng TB",
        };
        let head = h_flex()
            .flex_none()
            .items_center()
            .gap(px(4.))
            .child(strip)
            .child(div().flex_none().text_size(px(text_size::micro())).text_color(tk.text_tertiary).child(stat_name));
        v_flex().flex_none().gap(px(4.)).child(head).child(list)
    }

    fn board_sizes(&self) -> &'static BoardSizes {
        if self.compact { &OVERLAY_SIZES } else { &MODAL_SIZES }
    }

    /// Units of a board, cheapest first; `with_items` adds carry items.
    fn board_units(&self, snapshot: &MetaSnapshot, comp: &MetaComp, units: &[String], scope: &str, with_items: bool, cx: &App) -> Div {
        let sizes = self.board_sizes();
        wrap_row(sizes.unit_gap).gap_y(px(8.)).items_start().children(by_cost(snapshot, units).iter().map(|u| comp_unit_cell(snapshot, comp, u, scope, sizes.unit, with_items, cx)))
    }

    /// "Cấp N" / "#N" in front of a row.
    fn row_label(&self, label: String, cx: &App) -> Div {
        div()
            .flex_none()
            .w(px(self.board_sizes().label_w))
            .whitespace_nowrap()
            .text_size(px(text_size::caption()))
            .font_weight(FontWeight::MEDIUM)
            .text_color(tokens(cx).text_secondary)
            .child(label)
    }

    /// Number at the right edge of a row, with an optional muted line under it.
    fn row_stat(&self, value: String, caption: Option<String>, color: Hsla, cx: &App) -> Div {
        let tk = tokens(cx);
        v_flex()
            .flex_none()
            .w(px(self.board_sizes().stat_w))
            .items_end()
            .child(div().text_size(px(text_size::scaled(16.))).line_height(px(text_size::scaled(20.))).font_weight(FontWeight::SEMIBOLD).text_color(color).child(value))
            .children(caption.map(|c| div().whitespace_nowrap().text_size(px(text_size::micro())).text_color(tk.text_tertiary).child(c)))
    }

    fn early_rows(&self, snapshot: &MetaSnapshot, comp: &MetaComp, d: &CompDetails, cx: &mut Context<Self>) -> Vec<Div> {
        let tk = tokens(cx);
        let mut rows = Vec::new();
        for (level, boards) in &d.early {
            for (bi, b) in boards.iter().take(EARLY_PER_LEVEL).enumerate() {
                rows.push(
                    // Few rows: they share the height of the card (the board card next to it is
                    // usually taller) instead of leaving a hole under the last one.
                    h_flex()
                        .flex_grow(1.)
                        .flex_shrink_0()
                        .items_center()
                        .gap(px(self.board_sizes().gap))
                        .py(px(8.))
                        .when(!rows.is_empty(), |d| d.border_t_1().border_color(tk.divider))
                        .child(self.row_label(format!("Cấp {level}"), cx))
                        .child(self.board_units(snapshot, comp, &b.units, &format!("early{level}-{bi}"), false, cx).flex_1().min_w_0())
                        .child(self.row_stat(pct1(b.win_rate), None, grade_color(b.win_rate, 0.6, 0.5, true, cx), cx)),
                );
            }
        }
        rows
    }

    fn level_rows(&self, snapshot: &MetaSnapshot, comp: &MetaComp, d: &CompDetails, level: u8, cx: &mut Context<Self>) -> Vec<Div> {
        let tk = tokens(cx);
        d.options[&level]
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let mut traits = b.traits.clone();
                traits.sort_by(|a, b| b.1.cmp(&a.1));
                traits.truncate(MAX_TRAITS_SHOWN);
                h_flex()
                    .flex_none()
                    .items_center()
                    .gap(px(self.board_sizes().gap))
                    .py(px(8.))
                    .when(i > 0, |d| d.border_t_1().border_color(tk.divider))
                    .child(self.row_label(format!("#{}", i + 1), cx))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap(px(4.))
                            .child(wrap_row(4.).children(traits.iter().map(|(t, tier)| hover_card(format!("opt{level}-{i}-trait-{t}"), IconKind::Trait, t, trait_count_badge(snapshot, t, *tier, cx)))))
                            .child(self.board_units(snapshot, comp, &b.units, &format!("opt{level}-{i}"), true, cx)),
                    )
                    .child(self.row_stat(avg_place(b.avg_place), Some(format!("{} trận", fmt_games(b.games))), grade_color(b.avg_place, 4.35, 4.6, false, cx), cx))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::share_label;

    #[test]
    fn rare_levels_do_not_read_as_zero() {
        assert_eq!(share_label(0.001), "<1%");
        assert_eq!(share_label(0.373), "37%");
    }
}
