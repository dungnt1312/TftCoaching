//! Bottom of the "Triển khai" tab: what the game plan adds to the boards / levelling / shopping
//! above it. "Món ráp đầu tiên" per carry, champions to unlock, 3★ targets and the owner's own
//! record on this comp (Riot ID from "Cài đặt AI", `player_history_cache`).

use super::comp_detail_view::CompDetailView;
use super::tab_options::BLOCK_GAP;
use crate::comp_playbook_modal::modal_widgets::{item_with_name, muted, placement_square, wrap};
use crate::comp_view_parts::{hover_card, section_label, unit_chip};
use crate::design_tokens::{text_size, tokens};
use crate::format_helpers::avg_place;
use crate::game_icons::{IconKind, game_icon_card};
use crate::player_history_cache::{PlayerHistory, player_history};
use crate::ui::ui_layout::{section_title, ui_card};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use tft_core::comp_playbook::personal_record;
use tft_core::meta_snapshot::MetaSnapshot;

/// Smallest column width; columns wrap to the next line below it.
const CARD_MIN_W: f32 = 280.;

impl CompDetailView {
    pub(crate) fn render_plan_extras(&self, snapshot: &MetaSnapshot, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let plan = &self.plan;
        let card = |title: &str| ui_card(cx).flex_grow(1.).child(section_title(title.to_string(), None, cx));
        let column = || v_flex().flex_1().min_w(px(CARD_MIN_W)).gap(px(BLOCK_GAP));
        let mut columns: Vec<Div> = Vec::new();

        if !plan.first_items.is_empty() {
            columns.push(column().child(card("Món ráp đầu tiên cho chủ lực").child(v_flex().gap(px(8.)).children(plan.first_items.iter().map(|(unit, item)| {
                h_flex()
                    .items_center()
                    .gap(px(8.))
                    .child(game_icon_card(snapshot, IconKind::Champion, unit, 28., "plan-first-unit", cx))
                    .child(div().flex_none().text_color(tk.text_secondary).child(crate::ui::ui_button::button_icon("arrow-right", 13.)))
                    .child(item_with_name(snapshot, item, 24., &format!("plan-first-{unit}"), cx))
            })))));
        }
        if !plan.locked.is_empty() {
            // The card title already says "cần mở khóa": a row is the name, the level and the condition.
            columns.push(column().child(card(&format!("Tướng cần mở khóa ({})", plan.locked.len())).child(v_flex().gap(px(12.)).children(plan.locked.iter().map(|(unit, unlock)| {
                let name = h_flex()
                    .items_baseline()
                    .gap(px(6.))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(snapshot.unit_name(unit)))
                    .children(unlock.level_required.map(|level| div().text_size(px(text_size::caption())).text_color(tk.warning).child(format!("từ cấp {level}"))));
                h_flex()
                    .items_start()
                    .gap(px(10.))
                    .child(game_icon_card(snapshot, IconKind::Champion, unit, 36., "plan-unlock", cx))
                    .child(v_flex().flex_1().min_w_0().gap(px(2.)).child(name).children(unlock.conditions.iter().map(|c| muted(c.clone(), cx))))
            })))));
        }
        // 3★ targets and the own record are both short: one column, the record takes what is left.
        let mut last = column();
        if !plan.three_star.is_empty() {
            last = last.child(card("Mục tiêu 3★").flex_none().child(wrap(8.).children(plan.three_star.iter().map(|u| {
                hover_card(SharedString::from(format!("plan-3star-{u}")), IconKind::Champion, u, unit_chip(snapshot, u, Some(3), false, cx))
            }))));
        }
        columns.push(last.child(self.history_card(snapshot, card("Lịch sử của anh"), cx)));
        // Stretched, so the cards of a line end at the same height.
        h_flex().flex_wrap().items_stretch().gap(px(BLOCK_GAP)).children(columns)
    }

    /// The last searched player's record on this comp.
    fn history_card(&self, snapshot: &MetaSnapshot, card: Div, cx: &App) -> Div {
        match player_history(cx) {
            PlayerHistory::Idle | PlayerHistory::Loading => card.child(muted("Đang tải lịch sử đấu...", cx)),
            PlayerHistory::NoPlayer => card.child(muted("Chưa đặt Riot ID của anh: nhập ở Cài đặt AI (khung Trợ lý AI), lịch sử sẽ hiện ở đây.", cx)),
            PlayerHistory::Failed(err) => card.child(muted(format!("Không tải được lịch sử đấu: {err}"), cx)),
            PlayerHistory::Loaded { riot_id, matches } => {
                let index = snapshot.comps.iter().position(|c| c.id == self.comp_id);
                match index.and_then(|i| personal_record(snapshot, i, &matches)) {
                    None => card.child(muted(format!("{riot_id} chưa chơi đội hình này."), cx)),
                    Some(r) => {
                        let stat = |label: &str, value: String| v_flex().flex_none().min_w(px(64.)).child(div().font_weight(FontWeight::BOLD).child(value)).child(section_label(label.to_string(), cx));
                        card.child(muted(riot_id, cx))
                            .child(h_flex().flex_wrap().gap(px(20.)).child(stat("Số ván", r.games.to_string())).child(stat("Hạng TB", avg_place(r.avg_place))).child(stat("Top 4", format!("{:.0}%", r.top4_rate))))
                            .child(wrap(4.).children(r.recent.iter().map(|p| placement_square(*p, cx))))
                    }
                }
            }
        }
    }
}
