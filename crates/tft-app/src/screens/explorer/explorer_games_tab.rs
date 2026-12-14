//! "Trận gần đây" tab: the meta comps the sample boards fall into (click opens the comp), then the
//! sample boards themselves (placement, level, traits, units with stars and items). Player names are
//! never shown: they are dropped when the response is parsed.

use super::super::ExplorerScreen;
use super::ExplorerView;
use super::explorer_row_labels::{comp_traits_text, traits_line};
use super::explorer_table_view::table_message;
use crate::app_navigation::NavTarget;
use crate::comp_view_parts::{hover_card, link, tier_badge};
use crate::design_tokens::{grade_color, radius, text_size, tokens};
use crate::format_helpers::avg_place;
use crate::game_icons::{IconKind, game_icon};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::metatft_explorer_result::{BoardUnit, ExplorerBoard};
use tft_core::text_search::SearchKey;

const MAX_COMPS: usize = 6;

/// Gold, silver, bronze, 4th, then the bottom half (bars of the placement chart + board rows).
pub fn placement_color(place: usize) -> Hsla {
    match place {
        1 => rgb(0xd8b24a).into(),
        2 => rgb(0xa3a7ad).into(),
        3 => rgb(0x9c6b3f).into(),
        4 => rgb(0x5f7377).into(),
        _ => rgb(0x55585e).into(),
    }
}

impl ExplorerScreen {
    pub(crate) fn render_games_tab(&self, snapshot: &MetaSnapshot, view: &ExplorerView, cx: &mut Context<Self>) -> Div {
        let boards: Vec<&ExplorerBoard> = view
            .result
            .boards
            .iter()
            .filter(|b| self.placement.is_none_or(|p| b.placement == p))
            .filter(|b| {
                let names = || b.units.iter().map(|u| snapshot.unit_name(&u.id)).chain(comp_traits_text(snapshot, &b.traits)).collect::<Vec<_>>().join(" ");
                self.table_query.is_empty() || SearchKey::new([names().as_str()]).matches(&self.table_query)
            })
            .collect();
        let rows: Vec<Div> = boards.iter().take(self.shown_rows).enumerate().map(|(i, b)| render_board(i, b, snapshot, cx)).collect();
        v_flex()
            .gap(px(6.))
            .children(self.render_meta_comps(snapshot, view, cx))
            .when(rows.is_empty(), |d| d.child(table_message("Không có trận mẫu nào khớp.", cx)))
            .children(rows)
            .children(self.render_show_more(boards.len(), cx))
    }

    /// One wrapping line of the meta comps found in the sample.
    fn render_meta_comps(&self, snapshot: &MetaSnapshot, view: &ExplorerView, cx: &App) -> Option<Div> {
        let tk = tokens(cx);
        let comps: Vec<_> = view
            .comps
            .iter()
            .take(MAX_COMPS)
            .filter_map(|share| {
                let comp = snapshot.comps.iter().find(|c| c.id == share.comp_id)?;
                let body = h_flex()
                    .items_center()
                    .gap(px(6.))
                    .px(px(6.))
                    .py(px(3.))
                    .child(tier_badge(comp.tier, 18.))
                    .child(div().text_size(px(text_size::body())).child(comp.title.clone()))
                    .child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(format!("{} trận · {}", share.boards, avg_place(share.avg_place))));
                Some(link(SharedString::from(format!("explorer-comp-{}", comp.id)), NavTarget::Comp(comp.id.clone()), body))
            })
            .collect();
        (!comps.is_empty()).then(|| {
            let label = format!("Đội hình hay gặp trong {} trận mẫu:", view.result.boards.len());
            h_flex().flex_wrap().items_center().gap(px(6.)).pb(px(4.)).child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(label)).children(comps)
        })
    }
}

fn render_board(index: usize, b: &ExplorerBoard, snapshot: &MetaSnapshot, cx: &App) -> Div {
    let tk = tokens(cx);
    let color = placement_color(b.placement as usize);
    h_flex()
        .items_center()
        .gap(px(14.))
        .px(px(12.))
        .py(px(8.))
        .rounded(px(radius::MD))
        .border_l_4()
        .border_color(color)
        .bg(tk.fill_secondary.opacity(0.45))
        .child(
            v_flex()
                .flex_none()
                .w(px(52.))
                .child(div().text_size(px(text_size::title())).font_weight(FontWeight::BOLD).text_color(if b.placement <= 3 { color } else { tk.text_secondary }).child(b.placement.to_string()))
                .child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(format!("Cấp {}", b.level))),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(px(4.))
                .child(traits_line(&comp_traits_text(snapshot, &b.traits), cx))
                .child(h_flex().items_start().flex_wrap().gap(px(6.)).children(b.units.iter().enumerate().map(|(slot, u)| render_board_unit(format!("ex-board-{index}-{slot}"), u, snapshot, cx)))),
        )
}

/// Stars over the portrait, items under it.
fn render_board_unit(id: String, u: &BoardUnit, snapshot: &MetaSnapshot, cx: &App) -> Div {
    let stars = if u.star >= 2 { "★".repeat(u.star as usize) } else { String::new() };
    v_flex()
        .items_center()
        .gap(px(2.))
        .w(px(44.))
        .child(div().h(px(10.)).text_size(px(9.)).line_height(px(10.)).text_color(grade_color('B')).child(stars))
        .child(hover_card(SharedString::from(id.clone()), IconKind::Champion, &u.id, game_icon(snapshot, IconKind::Champion, &u.id, 38., cx)))
        .child(h_flex().h(px(14.)).gap(px(1.)).children(u.items.iter().take(3).enumerate().map(|(n, item)| {
            hover_card(SharedString::from(format!("{id}-{n}")), IconKind::Item, item, game_icon(snapshot, IconKind::Item, item, 14., cx))
        })))
}
