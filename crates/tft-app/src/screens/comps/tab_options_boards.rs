//! Left column of "Tùy Chọn & Bắt Đầu": the board tab strip ("Đầu Trận" + one tab per final level
//! with its share of games) and the boards of the chosen tab in a scrolling list. A row = rounded
//! "Cấp N" pill, champion portraits (cost border, stars above, lock badge, items under carriers,
//! names under) and the big stat on the right, like MetaTFT.

use super::comp_row_parts::grade_color;
use super::detail_widgets::{muted, wrap_row};
use super::tab_options::{BoardView, by_cost, default_view, level_tabs};
use crate::comp_view_parts::{hover_card, trait_count_badge};
use crate::design_tokens::{radius, text_size, tokens};
use crate::format_helpers::{avg_place, fmt_games, pct1};
use crate::game_icons::{IconKind, game_icon, game_icon_card};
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
const PORTRAIT: f32 = 38.;
const ITEM: f32 = 13.;

impl CompDetailView {
    /// One tab of the strip: label over a caption (share of games), underlined when active.
    fn board_tab(&self, id: String, label: String, caption: String, active: bool, view: BoardView, cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        v_flex()
            .id(SharedString::from(id))
            .flex_1()
            .items_center()
            .px(px(6.))
            .py(px(4.))
            .border_b_2()
            .border_color(if active { tk.accent_text } else { transparent_black() })
            .cursor_pointer()
            .text_color(if active { tk.text } else { tk.text_secondary })
            .hover(|s| s.text_color(tk.text))
            .child(div().whitespace_nowrap().text_size(px(text_size::body())).font_weight(FontWeight::BOLD).child(label))
            .child(div().h(px(14.)).text_size(px(text_size::micro())).text_color(tk.text_secondary).child(caption))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.board_view = Some(view);
                cx.notify();
            }))
    }

    pub(crate) fn render_board_column(&self, snapshot: &MetaSnapshot, comp: &MetaComp, d: &CompDetails, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let current = self.board_view.filter(|v| match v {
            BoardView::Early => !d.early.is_empty(),
            BoardView::Level(l) => level_tabs(d).contains(l),
        });
        let Some(current) = current.or_else(|| default_view(d)) else {
            return v_flex().child(muted("Chưa có dữ liệu phương án cho đội hình này.", cx));
        };
        let total: f64 = d.final_levels.iter().map(|l| l.games).sum();
        let share = |level: u8| d.final_levels.iter().find(|l| l.level == level).filter(|_| total > 0.).map(|l| pct1(l.games / total)).unwrap_or_default();

        let mut strip = h_flex().flex_none().border_b_1().border_color(tk.border);
        if !d.early.is_empty() {
            strip = strip.child(self.board_tab("comp-boards-early".into(), "Đầu Trận".into(), String::new(), current == BoardView::Early, BoardView::Early, cx));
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
        let list = v_flex().id(SharedString::from(format!("comp-board-list-{key}"))).pr(px(10.)).children(rows);
        v_flex().flex_none().gap(px(4.)).child(strip).child(list)
    }

    /// One champion of a board: stars row, portrait with hover card, carry items overlapping its
    /// bottom edge, name. Every cell has the same height so portraits line up.
    fn board_unit_cell(&self, snapshot: &MetaSnapshot, comp: &MetaComp, unit: &str, scope: &str, with_items: bool, cx: &App) -> Div {
        let tk = tokens(cx);
        let items: Vec<&String> = if with_items { comp.carries.iter().find(|c| c.unit == unit).map(|c| c.items.iter().take(3).collect()).unwrap_or_default() } else { Vec::new() };
        // Star data is per comp (final board), so early boards show none.
        let stars = if with_items && comp.three_star.iter().any(|u| u == unit) { "★★★" } else { "" };
        v_flex()
            .flex_none()
            .w(px(PORTRAIT + 8.))
            .items_center()
            .child(div().h(px(10.)).text_size(px(9.)).line_height(px(10.)).text_color(rgb(0xf5c542)).child(stars))
            .child(hover_card(format!("{scope}-{unit}"), IconKind::Champion, unit, game_icon(snapshot, IconKind::Champion, unit, PORTRAIT, cx).when(!comp.units.iter().any(|u| u == unit), |d| d.opacity(0.5))))
            .child(h_flex().h(px(ITEM)).mt(px(-(ITEM / 2.))).gap(px(1.)).children(items.iter().enumerate().map(|(k, item)| game_icon_card(snapshot, IconKind::Item, item, ITEM, &format!("{scope}-{unit}-{k}"), cx))))
            .child(div().w_full().overflow_hidden().whitespace_nowrap().text_ellipsis().text_center().text_size(px(10.)).line_height(px(12.)).text_color(tk.text).child(snapshot.unit_name(unit)))
    }

    /// Units of a board, cheapest first; `with_items` adds carry items.
    fn board_units(&self, snapshot: &MetaSnapshot, comp: &MetaComp, units: &[String], scope: &str, with_items: bool, cx: &App) -> Div {
        wrap_row(2.).items_start().children(by_cost(snapshot, units).iter().map(|u| self.board_unit_cell(snapshot, comp, u, scope, with_items, cx)))
    }

    /// Rounded "Cấp N" / "#N" pill at the left of a row.
    fn level_pill(&self, label: String, cx: &App) -> Div {
        let tk = tokens(cx);
        div()
            .flex_none()
            .w(px(54.))
            .py(px(7.))
            .rounded(px(radius::MD))
            .border_1()
            .border_color(tk.border)
            .bg(tk.fill_secondary)
            .text_center()
            .text_size(px(text_size::caption()))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(tk.text_secondary)
            .child(label)
    }

    /// Big number over a small caption at the right of a row.
    fn row_stat(&self, value: String, caption: String, color: Hsla, cx: &App) -> Div {
        let tk = tokens(cx);
        v_flex()
            .flex_none()
            .w(px(104.))
            .items_center()
            .child(div().text_size(px(20.)).line_height(px(24.)).font_weight(FontWeight::BOLD).text_color(color).child(value))
            .child(div().text_center().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(caption))
    }

    fn early_rows(&self, snapshot: &MetaSnapshot, comp: &MetaComp, d: &CompDetails, cx: &mut Context<Self>) -> Vec<Div> {
        let tk = tokens(cx);
        let mut rows = Vec::new();
        for (level, boards) in &d.early {
            for (bi, b) in boards.iter().take(EARLY_PER_LEVEL).enumerate() {
                rows.push(
                    h_flex()
                        .flex_none()
                        .items_center()
                        .gap(px(10.))
                        .py(px(6.))
                        .border_b_1()
                        .border_color(tk.divider)
                        .child(self.level_pill(format!("Cấp {level}"), cx))
                        .child(self.board_units(snapshot, comp, &b.units, &format!("early{level}-{bi}"), false, cx).flex_1().min_w_0())
                        .child(self.row_stat(pct1(b.win_rate), "Tỷ Lệ Thắng Vòng Đấu".into(), grade_color(b.win_rate, 0.6, 0.5, true, cx), cx)),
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
                    .gap(px(10.))
                    .py(px(6.))
                    .border_b_1()
                    .border_color(tk.divider)
                    .child(self.level_pill(format!("#{}", i + 1), cx))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap(px(2.))
                            .child(wrap_row(4.).children(traits.iter().map(|(t, tier)| hover_card(format!("opt{level}-{i}-trait-{t}"), IconKind::Trait, t, trait_count_badge(snapshot, t, *tier, cx)))))
                            .child(self.board_units(snapshot, comp, &b.units, &format!("opt{level}-{i}"), true, cx)),
                    )
                    .child(self.row_stat(avg_place(b.avg_place), format!("Hạng TB · {} trận", fmt_games(b.games)), grade_color(b.avg_place, 4.35, 4.6, false, cx), cx))
            })
            .collect()
    }
}
