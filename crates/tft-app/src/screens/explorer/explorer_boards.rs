//! "Đội hình hay gặp" (meta comps the sample boards fall into, click opens the comp) and
//! "Bảng gần đây" (best recent boards of the sample: placement, level, units with stars).

use super::super::ExplorerScreen;
use super::ExplorerView;
use crate::app_navigation::NavTarget;
use crate::comp_view_parts::{link, tier_badge};
use crate::design_tokens::{grade_color, radius, text_size, tokens};
use crate::format_helpers::avg_place;
use crate::game_icons::{IconKind, game_icon};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;

const MAX_COMPS: usize = 6;
const MAX_BOARDS: usize = 8;

impl ExplorerScreen {
    fn boards_card(&self, title: String, hint: String, cx: &App) -> Div {
        let tk = tokens(cx);
        v_flex()
            .flex_1()
            .min_w(px(420.))
            .gap(px(6.))
            .p(px(10.))
            .rounded(px(radius::LG))
            .border_1()
            .border_color(tk.border)
            .child(h_flex().items_baseline().gap(px(8.)).child(div().text_size(px(text_size::headline())).font_weight(FontWeight::SEMIBOLD).child(title)).child(
                div().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(hint),
            ))
    }

    pub(crate) fn render_boards(&self, snapshot: &MetaSnapshot, view: &ExplorerView, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let sample = view.result.boards.len();
        let comp_rows: Vec<Div> = view
            .comps
            .iter()
            .take(MAX_COMPS)
            .filter_map(|share| {
                let comp = snapshot.comps.iter().find(|c| c.id == share.comp_id)?;
                Some(link(
                    SharedString::from(format!("explorer-comp-{}", comp.id)),
                    NavTarget::Comp(comp.id.clone()),
                    h_flex()
                        .items_center()
                        .gap(px(8.))
                        .child(tier_badge(comp.tier, 18.))
                        .child(div().text_size(px(text_size::body())).child(comp.title.clone()))
                        .child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(format!("{} bảng · hạng TB {}", share.boards, avg_place(share.avg_place)))),
                ))
                .map(|l| div().child(l))
            })
            .collect();
        let mut boards: Vec<_> = view.result.boards.iter().collect();
        boards.sort_by_key(|b| (b.placement, std::cmp::Reverse(b.level)));
        let board_rows: Vec<Div> = boards
            .into_iter()
            .take(MAX_BOARDS)
            .map(|b| {
                let place_color = if b.placement <= 4 { tk.success } else { tk.danger };
                h_flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().flex_none().w(px(26.)).text_size(px(text_size::body())).font_weight(FontWeight::BOLD).text_color(place_color).child(format!("#{}", b.placement)))
                    .child(div().flex_none().w(px(40.)).text_size(px(text_size::caption())).text_color(tk.text_secondary).child(format!("Cấp {}", b.level)))
                    .child(h_flex().flex_wrap().gap(px(3.)).children(b.units.iter().map(|u| {
                        v_flex()
                            .items_center()
                            .child(div().h(px(10.)).text_size(px(9.)).line_height(px(10.)).text_color(grade_color('B')).child(if u.star >= 2 { "★".repeat(u.star as usize) } else { String::new() }))
                            .child(game_icon(snapshot, IconKind::Champion, &u.id, 30., cx))
                    })))
            })
            .collect();
        h_flex()
            .items_start()
            .flex_wrap()
            .gap(px(12.))
            .child(
                self.boards_card("Đội hình hay gặp".into(), format!("trong {sample} bảng mẫu gần đây"), cx)
                    .children(comp_rows)
                    .when(view.comps.is_empty(), |d| d.child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child("Chưa khớp đội hình meta nào (các bảng khá lẻ).")))
                    ,
            )
            .child(
                self.boards_card("Bảng gần đây tốt nhất".into(), "mẫu gần nhất từ MetaTFT".into(), cx)
                    .children(board_rows)
                    .when(sample == 0, |d| d.child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child("Không có bảng mẫu."))),
            )
    }
}
