//! Right column of "Tùy Chọn & Bắt Đầu" (MetaTFT's two-column body): "Bố Trí Đội Hình" hex board,
//! the levelling steps (level, round, average rerolls) and "Ưu Tiên Vòng Đi Chợ" (component
//! shopping priority, "›"-separated with ×N badges).

use super::detail_widgets::{levelling_label, muted};
use super::tab_options::SIDEBAR_W;
use crate::comp_playbook_modal::hex_board::render_hex_board;
use crate::design_tokens::{text_size, tokens};
use crate::game_icons::{IconKind, game_icon_card};
use super::comp_detail_view::CompDetailView;
use crate::ui::ui_button::button_icon;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::comp_details::CompDetails;
use tft_core::meta_snapshot::{MetaComp, MetaSnapshot};

/// Levels of the step row (MetaTFT shows 4-9).
const STEP_LEVELS: std::ops::RangeInclusive<u8> = 4..=9;
/// Averages below this many rerolls are noise at that level and are not shown.
const MIN_REROLLS_SHOWN: f64 = 0.5;
const STEP_W: f32 = 54.;
const PRIORITY_ICON: f32 = 30.;

/// "lvl 6" (reroll level) → "Cấp 6"; "Fast 8" and others as the row chip says them.
pub fn levelling_title(raw: &str) -> String {
    match levelling_label(raw).strip_prefix("Reroll ") {
        Some(level) => format!("Cấp {level}"),
        None => levelling_label(raw),
    }
}

/// Round text of a level step: the round players reach it, "-" when nobody has a timing for it.
pub fn step_round(d: &CompDetails, level: u8) -> String {
    d.level_timings.iter().find(|t| t.level == level).map(|t| t.stage_round.clone()).unwrap_or_else(|| "-".into())
}

/// Average rerolls shown under a level step, `None` when absent or negligible.
pub fn step_rerolls(d: &CompDetails, level: u8) -> Option<String> {
    d.avg_rerolls.get(&level).filter(|r| **r >= MIN_REROLLS_SHOWN).map(|r| format!("{r:.1}"))
}

impl CompDetailView {
    pub(crate) fn render_options_sidebar(&self, snapshot: &MetaSnapshot, comp: &MetaComp, d: &CompDetails, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let heading = |text: String| div().text_size(px(text_size::body())).font_weight(FontWeight::SEMIBOLD).text_color(tk.text_secondary).child(text);
        let mut root = v_flex().flex_none().w(px(SIDEBAR_W)).items_center().gap(px(10.)).pl(px(14.)).border_l_1().border_color(tk.border);
        root = root.child(heading("Bố Trí Đội Hình".into())).child(render_hex_board(snapshot, comp, d, SIDEBAR_W - 20., false, cx));

        let title = match comp.levelling.as_deref().map(levelling_title).filter(|l| !l.is_empty()) {
            Some(label) => div().flex().gap(px(4.)).text_size(px(text_size::body())).text_color(tk.text_secondary).child("Lên Cấp:").child(div().font_weight(FontWeight::BOLD).text_color(tk.text).child(label)),
            None => heading("Lên Cấp".into()),
        };
        root = root.child(title);
        if d.level_timings.is_empty() {
            root = root.child(muted("Chưa có dữ liệu nhịp lên cấp.", cx));
        } else {
            let column = |level: u8| {
                let rerolls = step_rerolls(d, level);
                v_flex()
                    .flex_none()
                    .w(px(STEP_W))
                    .items_center()
                    .gap(px(1.))
                    .child(div().text_size(px(text_size::caption())).font_weight(FontWeight::BOLD).child(format!("Cấp {level}")))
                    .child(h_flex().items_center().gap(px(1.)).text_color(tk.accent_text).child(button_icon("chevron-up", 14.)))
                    .child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(step_round(d, level)))
                    .child(
                        h_flex()
                            .h(px(16.))
                            .items_center()
                            .gap(px(2.))
                            .text_size(px(text_size::caption()))
                            .font_weight(FontWeight::BOLD)
                            .when(rerolls.is_some(), |r| r.child(div().text_color(rgb(0xe0a422)).child(button_icon("refresh", 11.))))
                            .children(rerolls),
                    )
            };
            root = root.child(h_flex().flex_none().children(STEP_LEVELS.map(column)));
        }

        let priority = snapshot.component_priority(comp);
        if !priority.is_empty() {
            root = root.child(heading("Ưu Tiên Vòng Đi Chợ".into())).child(h_flex().flex_wrap().justify_center().items_center().gap(px(3.)).children(priority.iter().enumerate().flat_map(|(i, (item, count))| {
                let icon = div()
                    .relative()
                    .flex_none()
                    .child(game_icon_card(snapshot, IconKind::Item, item, PRIORITY_ICON, &format!("prio{i}"), cx))
                    .child(
                        div()
                            .absolute()
                            .right(px(-2.))
                            .bottom(px(-2.))
                            .px(px(2.))
                            .rounded(px(3.))
                            .bg(hsla(0., 0., 0., 0.75))
                            .text_size(px(9.))
                            .line_height(px(11.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0xffffff))
                            .child(format!("x{count}")),
                    );
                let sep = (i + 1 < priority.len()).then(|| div().flex_none().text_color(tk.text_tertiary).child("›"));
                std::iter::once(icon.into_any_element()).chain(sep.map(IntoElement::into_any_element))
            })));
        }
        root
    }
}

#[cfg(test)]
mod tests {
    use super::{levelling_title, step_rerolls, step_round};
    use tft_core::comp_details::{CompDetails, LevelTiming};

    #[test]
    fn levelling_titles_follow_metatft_vi() {
        assert_eq!(levelling_title("lvl 6"), "Cấp 6");
        assert_eq!(levelling_title("Fast 8"), "Fast 8");
        assert_eq!(levelling_title(""), "");
    }

    #[test]
    fn steps_show_round_and_meaningful_rerolls_only() {
        let mut d = CompDetails::default();
        d.level_timings.push(LevelTiming { level: 6, stage_round: "3-2".into(), games: 1. });
        d.avg_rerolls.insert(6, 58.34);
        d.avg_rerolls.insert(5, 0.12);
        assert_eq!(step_round(&d, 6), "3-2");
        assert_eq!(step_round(&d, 4), "-");
        assert_eq!(step_rerolls(&d, 6).as_deref(), Some("58.3"));
        assert_eq!(step_rerolls(&d, 5), None);
        assert_eq!(step_rerolls(&d, 9), None);
    }
}
