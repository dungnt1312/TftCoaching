//! Fixed top of the playbook modal: tier, title, levelling / difficulty, headline stats and the
//! buttons (Hỏi AI, "Chép mã Team Planner", Ghim, "Xem trên trang Đội hình", ✕).

use super::{CompPlaybookModal, PlaybookEvent};
use crate::comp_view_parts::tier_badge;
use crate::design_tokens::{text_size, tokens};
use crate::format_helpers::{avg_place, fmt_games, pct1};
use crate::pinned_comps_state::{is_pinned, toggle_pinned};
use crate::pinned_comps_window::HOTKEY_LABEL;
use crate::ui::ui_button::{ButtonSize, ButtonVariant, button_icon, ui_button};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use crate::screens::comps_screen::comps::ask_ai_prompt::ask_ai_button;
use crate::screens::comps_screen::comps::hub_row_parts::lock_badge;
use tft_core::meta_snapshot::{Difficulty, MetaComp, MetaSnapshot};

/// "lvl 6" (MetaTFT slang for the reroll level) → "Reroll 6"; other labels unchanged.
fn levelling_label(raw: &str) -> String {
    let t = raw.trim();
    match t.get(..4) {
        Some(prefix) if prefix.eq_ignore_ascii_case("lvl ") => format!("Reroll {}", t[4..].trim()),
        _ => t.to_string(),
    }
}

fn difficulty_color(level: Difficulty, cx: &App) -> Hsla {
    let tk = tokens(cx);
    match level {
        Difficulty::Easy => tk.success,
        Difficulty::Medium => tk.warning,
        Difficulty::Hard => tk.danger,
    }
}

fn stat(label: &str, value: String, cx: &App) -> Div {
    let tk = tokens(cx);
    v_flex()
        .flex_none()
        .min_w(px(58.))
        .child(div().text_size(px(text_size::headline())).font_weight(FontWeight::BOLD).child(value))
        .child(div().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(label.to_string()))
}

impl CompPlaybookModal {
    pub(super) fn render_header(&self, snapshot: &MetaSnapshot, comp: &MetaComp, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let s = &comp.stats;
        let pinned = is_pinned(&comp.id, cx);
        let pin_tip: SharedString = if pinned {
            format!("Bỏ ghim khỏi cửa sổ trong game ({HOTKEY_LABEL})").into()
        } else {
            format!("Ghim lên cửa sổ trong game — {HOTKEY_LABEL} để bật/tắt (thay đội đang ghim)").into()
        };
        let (pin_id, page_id) = (comp.id.clone(), comp.id.clone());
        let buttons = h_flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .children(self.back_button(cx))
            .child(ask_ai_button("pb", &comp.id, &comp.title, ButtonVariant::Secondary, cx))
            .child(crate::riot_planner_code_copy::planner_code_icon_button(
                &format!("pb-{}", comp.id),
                tft_core::riot_team_planner_code::code_for_units(snapshot, &comp.units),
                ButtonSize::Md,
                cx,
            ))
            .child(
                ui_button("pb-pin", if pinned { ButtonVariant::Selected } else { ButtonVariant::Secondary }, ButtonSize::Md, false, false, cx)
                    .child(crate::ui::ui_button::button_icon("pushpin", 15.)).child(if pinned { "Bỏ ghim" } else { "Ghim" })
                    .tooltip(move |window, cx| Tooltip::new(pin_tip.clone()).build(window, cx))
                    .on_click(move |_, _, cx| toggle_pinned(&pin_id, cx)),
            )
            .child(
                ui_button("pb-open-page", ButtonVariant::Secondary, ButtonSize::Md, false, false, cx)
                    .child(crate::ui::ui_button::button_icon("external-link", 15.)).child("Xem trên trang Đội hình")
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(PlaybookEvent::OpenOnPage(crate::app_navigation::NavTarget::CompOnPage(page_id.clone()))))),
            )
            .child(
                ui_button("pb-close", ButtonVariant::Ghost, ButtonSize::Md, true, false, cx)
                    .child(button_icon("close", 16.))
                    .tooltip(|window, cx| Tooltip::new("Đóng (Esc)").build(window, cx))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(PlaybookEvent::Close))),
            );
        let pill = |text: String| {
            div().flex_none().px(px(7.)).py(px(1.)).rounded(px(6.)).bg(tk.fill_secondary).text_size(px(text_size::micro())).text_color(tk.text_secondary).child(text)
        };
        let identity = h_flex()
            .items_center()
            .gap(px(12.))
            .child(tier_badge(comp.tier, 40.))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(3.))
                    .child(div().text_size(px(text_size::title())).font_weight(FontWeight::BOLD).child(format!("Triển khai: {}", comp.title)))
                    .child(
                        h_flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(6.))
                            .when_some(comp.levelling.clone(), |d, l| d.child(pill(levelling_label(&l))))
                            .when_some(comp.difficulty_level, |d, level| {
                                d.child(div().text_size(px(text_size::caption())).text_color(difficulty_color(level, cx)).child(format!("Độ khó: {}", level.label())))
                            })
                            .when(comp.situational, |d| d.child(pill("Tình huống".to_string())))
                            .children(lock_badge(snapshot, comp, cx)),
                    ),
            )
            .child(buttons);
        let stats = h_flex()
            .flex_wrap()
            .gap(px(18.))
            .child(stat("Hạng TB", avg_place(s.avg_place), cx))
            .child(stat("Top 4", pct1(s.top4), cx))
            .child(stat("Nhất", pct1(s.win), cx))
            .child(stat("Tỉ lệ chọn", format!("{:.2}", comp.pick_rate), cx))
            .child(stat("Số trận", fmt_games(s.games), cx));
        v_flex().flex_none().gap(px(10.)).px(px(20.)).pt(px(16.)).pb(px(12.)).border_b_1().border_color(tk.border).child(identity).child(stats)
    }
}
