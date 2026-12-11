//! "Theo giai đoạn" (round win rate while a unit holds the item, vs every board of that stage, and
//! how often it is held) and "Cầm ở giai đoạn N" (holders of the picked stage). Clicking a stage
//! row picks the stage for the second card.

use super::ItemDetailView;
use super::holder_cards::{captions, unit_link};
use crate::design_tokens::{radius, text_size, tokens};
use crate::format_helpers::{fmt_games, pct1};
use crate::unit_detail_view::widgets::{card, card_title, muted, num_cell};
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::item_detail_stats::ItemDetailData;
use tft_core::meta_snapshot::MetaSnapshot;

const TOP_STAGE_HOLDERS: usize = 6;

/// Green when the round win rate beats the stage's baseline by a point, orange when below.
fn vs_base_color(rate: f64, base: f64, cx: &App) -> Hsla {
    let tk = tokens(cx);
    if base <= 0. {
        tk.text
    } else if rate - base >= 0.01 {
        tk.success
    } else if base - rate >= 0.01 {
        rgb(0xf0a030).into()
    } else {
        tk.text
    }
}

impl ItemDetailView {
    pub(super) fn stage_card(&self, data: Option<&ItemDetailData>, loading: bool, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let mut c = card(cx).w(px(320.)).flex_none().child(card_title("Theo giai đoạn", cx)).child(captions(&[(70., "Thắng vòng"), (60., "Tỉ lệ cầm"), (64., "Số vòng")], cx));
        let stages = data.map_or(&[][..], |d| &d.stages[..]);
        for s in stages {
            let stage = s.stage;
            let picked = stage == self.stage;
            c = c.child(
                h_flex()
                    .id(SharedString::from(format!("idv-stage-{stage}")))
                    .items_center()
                    .gap(px(6.))
                    .px(px(6.))
                    .py(px(3.))
                    .rounded(px(radius::MD))
                    .cursor_pointer()
                    .when(picked, |d| d.bg(tk.selected))
                    .hover(|st| st.bg(tk.hover))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.stage = stage;
                        cx.notify();
                    }))
                    .child(div().text_size(px(text_size::body())).font_weight(FontWeight::SEMIBOLD).child(format!("Giai đoạn {stage}")))
                    .child(div().flex_1())
                    .child(num_cell(70., pct1(s.round_win), vs_base_color(s.round_win, s.base_round_win, cx)))
                    .child(num_cell(60., s.play_rate.map_or_else(|| "—".to_string(), pct1), tk.text))
                    .child(num_cell(64., fmt_games(s.rounds as f64), tk.text_secondary)),
            );
        }
        if stages.is_empty() {
            c = c.child(muted(if loading { "Đang tải…" } else { "Chưa đủ dữ liệu." }, cx));
        } else {
            c = c.child(muted("Xanh = thắng vòng nhiều hơn mức chung của giai đoạn đó. Bấm một giai đoạn để xem ai cầm.", cx));
        }
        c
    }

    pub(super) fn stage_holders_card(&self, snapshot: &MetaSnapshot, data: Option<&ItemDetailData>, loading: bool, cx: &App) -> Div {
        let tk = tokens(cx);
        let base = data.and_then(|d| d.stages.iter().find(|s| s.stage == self.stage)).map_or(0., |s| s.base_round_win);
        let mut c = card(cx).w(px(300.)).flex_none().child(card_title(format!("Cầm ở giai đoạn {}", self.stage), cx)).child(captions(&[(70., "Thắng vòng"), (60., "Số vòng")], cx));
        let mut any = false;
        if let Some(d) = data {
            for h in d.holders_at(self.stage).take(TOP_STAGE_HOLDERS) {
                any = true;
                c = c.child(
                    h_flex()
                        .items_center()
                        .gap(px(6.))
                        .child(unit_link(snapshot, &h.unit, 28., &format!("idv-st{}", self.stage), cx))
                        .child(div().flex_1())
                        .child(num_cell(70., pct1(h.round_win), vs_base_color(h.round_win, base, cx)))
                        .child(num_cell(60., fmt_games(h.rounds as f64), tk.text_secondary)),
                );
            }
        }
        if !any {
            c = c.child(muted(if loading { "Đang tải…" } else { "Chưa đủ dữ liệu." }, cx));
        }
        c
    }
}
