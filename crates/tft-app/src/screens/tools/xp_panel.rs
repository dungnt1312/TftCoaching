//! "Kinh nghiệm lên cấp": gold needed to reach the next level / 8 / 9
//! (maths in `tft_core::level_xp_calculator`).

use super::fields::{Field, stepper};
use crate::comp_view_parts::card;
use crate::design_tokens::{text_size, tokens};
use crate::screens::tools_screen::ToolsScreen;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use tft_core::level_xp_calculator::{XP_TO_NEXT, gold_for_xp, xp_to_reach};

fn row(cells: [String; 3], header: bool, cx: &App) -> Div {
    let tk = tokens(cx);
    h_flex().items_center().py(px(3.)).children(cells.into_iter().enumerate().map(|(i, c)| {
        let d = div().w(px(if i == 0 { 150. } else { 110. })).flex_none().child(c);
        match (header, i) {
            (true, _) => d.text_size(px(text_size::caption())).text_color(tk.text_secondary),
            (false, 0) => d.font_weight(FontWeight::SEMIBOLD),
            _ => d.text_center(),
        }
    }))
}

/// The whole "Kinh nghiệm lên cấp" card.
pub fn xp_card(this: &ToolsScreen, cx: &mut Context<ToolsScreen>) -> Stateful<Div> {
    let tk = tokens(cx);
    let level = this.values[Field::XpLevel.index()] as u8;
    let (xp, rounds) = (this.values[Field::XpCurrent.index()], this.values[Field::Rounds.index()]);
    let mut targets = vec![level + 1];
    targets.extend([8u8, 9].into_iter().filter(|t| *t > level + 1));
    let rows = targets.into_iter().map(|t| match xp_to_reach(level, xp, t) {
        Some(missing) => row([format!("Lên cấp {t}"), format!("{missing} XP"), format!("{} vàng", gold_for_xp(missing, rounds))], false, cx),
        None => row([format!("Lên cấp {t}"), "–".into(), "–".into()], false, cx),
    }).collect::<Vec<_>>();
    card("tools-xp-card", false, cx)
        .child(crate::ui::ui_layout::section_title("Kinh nghiệm lên cấp", None, cx))
        .child(
            h_flex()
                .flex_wrap()
                .gap_x(px(28.))
                .gap_y(px(8.))
                .children([Field::XpLevel, Field::XpCurrent, Field::Rounds].map(|f| stepper(this, f, cx))),
        )
        .child(v_flex().child(row(["Mục tiêu", "XP còn thiếu", "Vàng cần mua"].map(String::from), true, cx)).children(rows))
        .child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(format!(
            "4 vàng = 4 XP (mua theo lượt 4). XP cần để lên cấp kế: {}. Đã trừ XP tự nhiên của số vòng sẽ qua. \
             Bảng XP chuẩn, có thể lệch theo mùa.",
            XP_TO_NEXT[usize::from(level - 1)]
        )))
}
