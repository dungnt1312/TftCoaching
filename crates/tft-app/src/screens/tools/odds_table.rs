//! Shop odds table (levels 1..10 x costs 1..5) with the pool size of each cost in the current set.

use crate::comp_view_parts::{card, cost_color};
use crate::design_tokens::{text_size, tokens};
use crate::screens::tools_screen::ToolsScreen;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::shop_odds_calculator::{MAX_LEVEL, POOL_COPIES, SHOP_ODDS};

const LABEL_W: f32 = 70.;
const CELL_W: f32 = 112.;

fn cell(text: impl Into<SharedString>, color: Hsla, bold: bool) -> Div {
    div().w(px(CELL_W)).flex_none().text_center().text_color(color).when(bold, |d| d.font_weight(FontWeight::SEMIBOLD)).child(text.into())
}

/// Card with the odds table; the row of my level and the column of the picked champion are highlighted.
pub fn odds_card(this: &ToolsScreen, cx: &App) -> Stateful<Div> {
    let tk = tokens(cx);
    let my_level = this.values[super::fields::Field::Level.index()] as usize;
    let hot_cost = this.target_cost();
    let header = h_flex().items_center().child(div().w(px(LABEL_W)).flex_none()).children((1..=5usize).map(|c| {
        let champs = this.champs_per_cost[c - 1];
        v_flex()
            .w(px(CELL_W))
            .flex_none()
            .items_center()
            .child(div().font_weight(FontWeight::BOLD).text_color(cost_color(c as u8)).child(format!("{c} vàng")))
            .child(div().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(format!("{champs} tướng × {}", POOL_COPIES[c - 1])))
            .child(div().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(format!("= {} bản", champs * POOL_COPIES[c - 1])))
    }));
    let rows = (1..=MAX_LEVEL).map(|level| {
        let mine = level == my_level;
        h_flex()
            .items_center()
            .py(px(3.))
            .rounded(px(6.))
            .when(mine, |d| d.bg(tk.fill_secondary))
            .child(div().w(px(LABEL_W)).flex_none().pl(px(8.)).font_weight(FontWeight::SEMIBOLD).child(format!("Cấp {level}")))
            .children((1..=5usize).map(|c| {
                let v = SHOP_ODDS[level - 1][c - 1];
                let color = if v == 0 { tk.text_disabled } else if hot_cost == Some(c) { tk.accent_text } else { tk.text };
                cell(if v == 0 { "–".to_string() } else { format!("{v}%") }, color, hot_cost == Some(c) && v > 0)
            }))
    });
    card("tools-odds-card", false, cx)
        .child(crate::ui::ui_layout::section_title("Tỉ lệ ra tướng theo cấp (mỗi ô shop)", None, cx))
        .child(header)
        .children(rows)
        .child(
            div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(
                "Số liệu chuẩn của mùa (tỉ lệ + số bản mỗi tướng: 30/25/18/10/9), có thể lệch theo mùa/bản vá. \
                 Tướng 7 vàng (cơ chế mùa) không nằm trong bảng này.",
            ),
        )
}
