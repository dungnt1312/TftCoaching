//! Tabbed panel under the top cards: tab bar ("Bộ đồ | Trang bị | Vị trí | Đội hình | Xu hướng"),
//! the filter row (star chips, artifact toggle, open in Explorer) and the builds / items tables
//! (tier, avg place, place change, win rate, frequency). Position / comps / trends live in
//! `tabs_other_panels`.

use super::widgets::{card, delta_color, item_strip, letter_badge, muted, num_cell, signed};
use super::{DetailTab, UnitDetailView};
use crate::app_navigation::{NavTarget, Page, navigate};
use crate::design_tokens::{radius, text_size, tokens};
use crate::format_helpers::{avg_place, fmt_games, pct1};
use crate::game_icons::{IconKind, game_icon_card};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, ui_button};
use crate::ui::ui_table_sort::{SortCol, SortValue, SortableTables as _, sort_head};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::unit_detail_stats::{ScoredRow, UnitDetailData};

const TABS: [(DetailTab, &str); 5] =
    [(DetailTab::Builds, "Bộ đồ"), (DetailTab::Items, "Trang bị"), (DetailTab::Position, "Vị trí"), (DetailTab::Comps, "Đội hình"), (DetailTab::Trends, "Xu hướng")];

impl UnitDetailView {
    pub(super) fn tabs_panel(&self, snapshot: &MetaSnapshot, data: Option<&UnitDetailData>, loading: bool, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let tab_bar = h_flex().justify_center().gap(px(6.)).border_b_1().border_color(tk.divider).children(TABS.iter().map(|(tab, label)| {
            let (tab, active) = (*tab, self.tab == *tab);
            div()
                .id(SharedString::from(format!("ud-tab-{label}")))
                .px(px(16.))
                .py(px(8.))
                .cursor_pointer()
                .text_size(px(text_size::body()))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if active { tk.text } else { tk.text_secondary })
                .border_b_2()
                .border_color(if active { tk.accent_text } else { transparent_black() })
                .hover(|s| s.text_color(tk.text))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.tab = tab;
                    cx.notify();
                }))
                .child(*label)
        }));
        let body = match self.tab {
            DetailTab::Builds | DetailTab::Items => {
                let rows: &[ScoredRow] = data.map_or(&[], |d| if self.tab == DetailTab::Builds { &d.builds } else { &d.items });
                v_flex().gap(px(8.)).child(self.filter_row(cx)).child(self.score_table(snapshot, rows, loading, cx))
            }
            DetailTab::Position => self.position_panel(snapshot, data, cx),
            DetailTab::Comps => self.comps_panel(snapshot, cx),
            DetailTab::Trends => self.trends_panel(data, loading, cx),
        };
        card(cx).p(px(0.)).gap(px(0.)).child(tab_bar).child(v_flex().p(px(12.)).child(body))
    }

    /// Star chips (★ ★★ ★★★ = which star levels count), artifact toggle, link to the Explorer.
    fn filter_row(&self, cx: &mut Context<Self>) -> Div {
        let chip = |id: &'static str, label: &'static str, active: bool, cx: &App| {
            ui_button(id, if active { ButtonVariant::Selected } else { ButtonVariant::Secondary }, ButtonSize::Sm, false, false, cx).child(label)
        };
        let star = |star: u8, label: &'static str, id: &'static str, cx: &mut Context<Self>| {
            chip(id, label, self.query.stars.contains(&star), cx).on_click(cx.listener(move |this, _, _, cx| this.toggle_star(star, cx)))
        };
        h_flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .child(muted("Sao", cx))
            .child(star(1, "★", "ud-star-1", cx))
            .child(star(2, "★★", "ud-star-2", cx))
            .child(star(3, "★★★", "ud-star-3", cx))
            .child(chip("ud-artifacts", "Đồ cổ vật", self.query.artifacts, cx).on_click(cx.listener(|this, _, _, cx| this.toggle_artifacts(cx))))
            .child(
                ui_button("ud-open-explorer", ButtonVariant::Ghost, ButtonSize::Sm, false, false, cx)
                    .child(crate::ui::ui_button::button_icon("search", 13.)).child("Mở trong Khám phá")
                    .on_click(|_, _, cx| navigate(NavTarget::Page(Page::Explorer), cx)),
            )
    }

    fn score_table(&self, snapshot: &MetaSnapshot, rows: &[ScoredRow], loading: bool, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let builds = self.tab == DetailTab::Builds;
        let table = if builds { "ud-builds" } else { "ud-items" };
        let head = |w: f32, t: &'static str, col: SortCol| sort_head(self, table, col, t, cx).w(px(w)).flex_none().justify_end();
        let header = h_flex()
            .items_center()
            .gap(px(8.))
            .px(px(8.))
            .py(px(5.))
            .border_b_1()
            .border_color(tk.divider)
            .text_size(px(text_size::caption()))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(tk.text_secondary)
            // A build has no name to sort by.
            .child(if builds { div().flex_1().child("Bộ đồ") } else { div().flex_1().flex().child(sort_head(self, table, SortCol::Name, "Trang bị", cx)) })
            .child(head(34., "Bậc", SortCol::Rank))
            .child(head(62., "Hạng TB", SortCol::Avg))
            .child(head(66., "Thay đổi", SortCol::Change))
            .child(head(74., "Tỉ lệ nhất", SortCol::Win))
            .child(head(96., "Tần suất", SortCol::Games));
        let shown = self.shown_rows.min(rows.len());
        let sorted = self.table_sorts().sorted(table, rows, |r, col| match col {
            SortCol::Rank => "SABCD".find(r.tier).map(|i| i as f64).into(),
            SortCol::Avg => r.avg_place.into(),
            SortCol::Change => r.place_change.into(),
            SortCol::Win => r.win.into(),
            SortCol::Games => (r.games as f64).into(),
            _ => SortValue::text(&snapshot.item_name(&r.items[0])),
        });
        let list = sorted.into_iter().take(shown).enumerate().map(|(i, r)| {
            let name = if builds { String::new() } else { snapshot.item_name(&r.items[0]) };
            let build_cell = if builds {
                h_flex().flex_1().min_w_0().child(item_strip(snapshot, &r.items, 32., &format!("ud-row{i}"), cx))
            } else {
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap(px(8.))
                    .child(game_icon_card(snapshot, IconKind::Item, &r.items[0], 32., &format!("ud-irow{i}"), cx))
                    .child(div().text_size(px(text_size::body())).child(name))
            };
            h_flex()
                .items_center()
                .gap(px(8.))
                .px(px(8.))
                .py(px(4.))
                .rounded(px(radius::MD))
                .when(i % 2 == 1, |d| d.bg(tk.surface_subtle))
                .child(build_cell)
                .child(div().w(px(34.)).flex_none().flex().justify_end().child(letter_badge(r.tier, cx)))
                .child(num_cell(62., avg_place(r.avg_place), tk.text))
                .child(num_cell(66., signed(r.place_change), delta_color(r.place_change * 2., cx)))
                .child(num_cell(74., pct1(r.win), tk.text))
                .child(
                    h_flex()
                        .w(px(96.))
                        .flex_none()
                        .justify_end()
                        .items_baseline()
                        .gap(px(5.))
                        .child(div().text_size(px(text_size::body())).child(fmt_games(r.games as f64)))
                        .child(div().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(pct1(r.share))),
                )
        });
        let more = rows.len() > shown;
        v_flex()
            .child(header)
            .children(list)
            .when(rows.is_empty(), |d| d.child(div().p(px(12.)).child(muted(if loading { "Đang tải…" } else { "Chưa đủ dữ liệu cho bộ lọc này." }, cx))))
            .when(more, |d| {
                d.child(div().flex().justify_center().p(px(8.)).child(
                    ui_button("ud-more", ButtonVariant::Secondary, ButtonSize::Sm, false, false, cx).child(crate::ui::ui_button::button_icon("chevron-down", 13.)).child(format!("Xem thêm ({} còn lại)", rows.len() - shown)).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.shown_rows += super::PAGE_ROWS;
                            cx.notify();
                        },
                    )),
                ))
            })
    }
}
