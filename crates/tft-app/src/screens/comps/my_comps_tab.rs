//! "Đội hình" page tabs: "Đội hình meta" (the MetaTFT list) and "Đội hình của tôi" — the teams
//! saved in the "Xếp đội hình" modal or by the AI chat (`save_team_comp`), read from the shared
//! `BuilderScreen` (its saved list is disk-backed). The strip's "Xếp đội hình" button and each
//! card open the builder modal (`NavTarget::OpenBuilder`).

use crate::app_navigation::{NavTarget, navigate};
use crate::comp_view_parts::time_ago;
use crate::design_tokens::{radius, text_size, tokens};
use crate::game_icons::{IconKind, game_icon};
use crate::screens::comps_screen::CompsScreen;
use crate::ui::ui_button::{ButtonSize, ButtonVariant, button_icon, ui_button};
use crate::ui::ui_layout::{underline_tab, underline_tab_strip};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::team_planner_store::SavedTeam;

/// Which list the "Đội hình" page shows.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum CompsTab {
    #[default]
    Meta,
    Mine,
}

impl CompsScreen {
    pub(crate) fn render_tab_strip(&self, cx: &mut Context<Self>) -> Div {
        let count = self.builder.read(cx).saved_teams().len();
        let tab = |id: &'static str, label: String, which: CompsTab, cx: &mut Context<Self>| {
            underline_tab(id, label, self.tab == which, cx).on_click(cx.listener(move |this, _, window, cx| {
                this.tab = which;
                if which == CompsTab::Meta {
                    this.focus_search_quiet(window, cx);
                }
                cx.notify();
            }))
        };
        let builder = ui_button("comps-open-builder", ButtonVariant::Primary, ButtonSize::Sm, false, false, cx)
            .flex_none()
            .mb(px(6.))
            .child(button_icon("edit", 13.))
            .child("Xếp đội hình")
            .on_click(|_, _, cx| navigate(NavTarget::OpenBuilder, cx));
        underline_tab_strip(cx)
            .child(tab("comps-tab-meta", "Đội hình meta".into(), CompsTab::Meta, cx))
            .child(tab("comps-tab-mine", format!("Đội hình của tôi ({count})"), CompsTab::Mine, cx))
            .child(div().flex_1())
            .child(builder)
    }

    /// The "Đội hình của tôi" tab body: a hint row + one card per saved team (newest first).
    pub(crate) fn render_my_comps(&mut self, snapshot: &MetaSnapshot, cx: &mut Context<Self>) -> AnyElement {
        let tk = tokens(cx);
        // Picks up teams the AI chat saved since the last frame.
        self.builder.update(cx, |b, cx| b.refresh_saved_if_stale(cx));
        let teams: Vec<SavedTeam> = self.builder.read(cx).saved_teams().to_vec();
        let hint = div()
            .flex_none()
            .text_size(px(text_size::caption()))
            .text_color(tk.text_secondary)
            .child("Đội hình bạn lưu trong Xếp đội hình hoặc nhờ AI tạo (VD: \"tạo và lưu đội hình K/DA reroll\"). Bấm một đội hình để mở trên bàn cờ.");
        let cards: Vec<Stateful<Div>> = teams.iter().enumerate().map(|(i, team)| self.render_saved_card(snapshot, i, team, cx)).collect();
        let empty = cards.is_empty();
        v_flex()
            .flex_1()
            .min_h_0()
            .gap(px(10.))
            .child(hint)
            .child(
                div().relative().flex_1().min_h_0().child(
                    v_flex()
                        .id("my-comps-list")
                        .size_full()
                        .overflow_y_scrollbar()
                        .pr(px(crate::ui::ui_layout::SCROLL_GUTTER))
                        .gap(px(8.))
                        .children(cards)
                        .when(empty, |d| d.child(div().p(px(24.)).text_color(tk.text_secondary).child("Chưa lưu đội hình nào."))),
                ),
            )
            .into_any_element()
    }

    fn render_saved_card(&self, s: &MetaSnapshot, i: usize, team: &SavedTeam, cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        let board = &team.board;
        let traits: Vec<String> = board.traits(s).iter().filter(|t| t.tier > 0).map(|t| format!("{} {}", s.trait_name(&t.id), t.count)).collect();
        // Champion portrait with its stars above and items below, in board order.
        let units = board.cells.iter().flatten().map(|p| {
            v_flex()
                .flex_none()
                .items_center()
                .gap(px(1.))
                .child(div().h(px(12.)).text_size(px(text_size::micro())).text_color(tk.accent_text).child("★".repeat(p.star as usize)))
                .child(game_icon(s, IconKind::Champion, &p.unit, 40., cx))
                .child(h_flex().h(px(14.)).gap(px(1.)).children(p.items.iter().map(|item| game_icon(s, IconKind::Item, item, 14., cx))))
        });
        let (open_name, delete_name) = (team.name.clone(), team.name.clone());
        let open = ui_button(("my-comp-open", i), ButtonVariant::Secondary, ButtonSize::Sm, false, false, cx)
            .child(button_icon("edit", 13.))
            .child("Mở trên bàn cờ");
        let delete = ui_button(("my-comp-delete", i), ButtonVariant::Ghost, ButtonSize::Sm, true, false, cx).child(button_icon("trash", 14.)).on_click(cx.listener(
            move |this, _, _, cx| {
                cx.stop_propagation();
                let name = delete_name.clone();
                this.builder.update(cx, |b, cx| b.delete_saved(&name, cx));
                cx.notify();
            },
        ));
        v_flex()
            .id(("my-comp", i))
            .flex_none()
            .gap(px(8.))
            .p(px(12.))
            .rounded(px(radius::LG))
            .border_1()
            .border_color(tk.border)
            .bg(tk.surface)
            .cursor_pointer()
            .hover(|d| d.bg(tk.hover))
            .on_click(cx.listener(move |this, _, _, cx| {
                let name = open_name.clone();
                this.builder.update(cx, |b, cx| b.open_saved(&name, cx));
                navigate(NavTarget::OpenBuilder, cx);
            }))
            .child(
                h_flex()
                    .gap(px(8.))
                    .items_center()
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(div().truncate().font_weight(FontWeight::SEMIBOLD).child(team.name.clone()))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(text_size::caption()))
                                    .text_color(tk.text_secondary)
                                    .child(format!("{} tướng · lưu {}", board.unit_count(), time_ago(team.saved_ms))),
                            ),
                    )
                    .child(open)
                    .child(delete),
            )
            .child(h_flex().flex_wrap().gap(px(6.)).children(units))
            .when(!traits.is_empty(), |d| d.child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(traits.join(" · "))))
    }
}
