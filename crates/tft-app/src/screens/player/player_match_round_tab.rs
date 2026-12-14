//! "Chi tiết vòng" tab of the match modal (needs a recording): the rounds on the left, both boards
//! facing each other with the bench below, the result + damage of every champion on the right, and
//! every shop of the round. ← / → step through the rounds (`PlayerScreen::step_round`).

use super::player_match_recap_tab::compact;
use super::player_match_round_board::{battle_board, battle_board_width};
use super::player_match_row::render_unit;
use super::player_match_timeline_tab::{bench_items, outcome_text};
use crate::comp_view_parts::section_label;
use crate::design_tokens::{radius, text_size, tokens};
use crate::game_icons::{IconKind, game_icon, game_icon_card};
use crate::screens::player_screen::PlayerScreen;
use crate::ui::ui_button::{ButtonSize, IconButtonVariant, ui_icon_button};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::match_timeline::{MatchTimeline, ShopSlot, TimelineRound, UnitDamage};
use tft_core::meta_snapshot::MetaSnapshot;

const LIST_W: f32 = 168.;
const LIST_H: f32 = 520.;
const SHOP_PX: f32 = 28.;
/// Damage types: physical / magic / true (the game's own colours).
const DAMAGE_TYPES: [(&str, u32); 3] = [("Vật lý", 0xe07a33), ("Phép", 0x3f9be8), ("Chuẩn", 0xd5dbe1)];

impl PlayerScreen {
    pub(crate) fn render_round_detail(&self, snapshot: &MetaSnapshot, t: &MatchTimeline, cx: &mut Context<Self>) -> Div {
        let at = self.selected_round(t);
        let Some(r) = t.rounds.get(at) else { return div() };
        let muted = |text: &'static str, cx: &App| div().text_size(px(text_size::caption())).text_color(tokens(cx).text_secondary).child(text);
        // Entries are direct children: `scroll_to_item` counts them.
        let list = v_flex()
            .id("pm-round-list")
            .flex_none()
            .w(px(LIST_W))
            .h(px(LIST_H))
            .gap(px(2.))
            .overflow_y_scroll()
            .track_scroll(&self.timeline.round_scroll)
            .children(t.rounds.iter().enumerate().map(|(i, r)| round_entry(i, r, i == at, cx).on_click(cx.listener(move |this, _, _, cx| this.select_round(i, cx)))));

        let items = bench_items(snapshot, r);
        let middle = v_flex()
            .flex_none()
            .w(px(battle_board_width()))
            .gap(px(8.))
            .child(battle_board(snapshot, r, cx))
            .child(section_label("Hàng chờ", cx))
            .child(if r.bench.is_empty() {
                muted("Trống", cx).into_any_element()
            } else {
                h_flex().flex_wrap().gap(px(4.)).children(r.bench.iter().enumerate().map(|(s, u)| render_unit(snapshot, "round-bench", s, &u.unit, cx))).into_any_element()
            })
            .when(!items.is_empty(), |d| {
                d.child(section_label("Đồ chưa dùng", cx))
                    .child(h_flex().flex_wrap().gap(px(3.)).children(items.iter().enumerate().map(|(s, item)| game_icon_card(snapshot, IconKind::Item, item, 24., &format!("round-item-{s}"), cx))))
            });

        let side = v_flex()
            .flex_1()
            .min_w(px(250.))
            .gap(px(12.))
            .child(self.round_header(t, at, r, cx))
            .child(damage_list(snapshot, "Sát thương của bạn", "me", &r.damage, cx))
            .when(r.pvp, |d| d.child(damage_list(snapshot, "Sát thương đối thủ", "opp", &r.opponent_damage, cx)));

        let shops = (!r.shops.is_empty()).then(|| {
            let title = if r.rolls > 0 { format!("Cửa hàng · {} lần roll", r.rolls) } else { "Cửa hàng".to_string() };
            v_flex()
                .gap(px(6.))
                .child(section_label(format!("{title} (viền sáng = đã mua)"), cx))
                .child(h_flex().flex_wrap().gap(px(8.)).children(r.shops.iter().enumerate().map(|(i, slots)| shop_row(snapshot, i, slots, cx))))
        });
        v_flex().gap(px(14.)).child(h_flex().items_start().gap(px(16.)).child(list).child(middle).child(side)).children(shops)
    }

    /// "‹ Vòng 4-2 · Thua trước X ›" and the round's numbers.
    fn round_header(&self, t: &MatchTimeline, at: usize, r: &TimelineRound, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let (result, color) = outcome_text(r.outcome, cx);
        let step = |id: &'static str, icon: &'static str, forward: bool, disabled: bool| {
            ui_icon_button(id, icon, IconButtonVariant::Ghost, ButtonSize::Sm, false, disabled, cx)
                .tooltip(move |window, cx| Tooltip::new(if forward { "Vòng sau (→)" } else { "Vòng trước (←)" }).build(window, cx))
                .when(!disabled, |b| b.on_click(cx.listener(move |this, _, _, cx| {
                    this.step_round(forward, cx);
                })))
        };
        let previous = step("pm-round-prev", "arrow-left", false, at == 0);
        let next = step("pm-round-next", "arrow-right", true, at + 1 >= t.rounds.len());
        let mut facts = vec![format!("{} → {} máu", r.health_before, r.health), format!("cấp {}", r.level)];
        facts.extend(r.gold.map(|g| format!("còn {g} vàng")));
        if r.rolls > 0 {
            facts.push(format!("roll {}", r.rolls));
        }
        let versus = match (r.pvp, r.opponent.is_empty()) {
            (false, _) => "Đánh quái".to_string(),
            (true, true) => "Gặp người chơi".to_string(),
            (true, false) => format!("Gặp {}", r.opponent_name()),
        };
        v_flex()
            .gap(px(2.))
            .child(
                h_flex()
                    .items_center()
                    .gap(px(6.))
                    .child(previous)
                    .child(div().text_size(px(text_size::headline())).font_weight(FontWeight::BOLD).child(format!("Vòng {}", r.label)))
                    .child(div().text_size(px(text_size::headline())).font_weight(FontWeight::BOLD).text_color(color).child(result))
                    .child(next),
            )
            .child(div().truncate().text_size(px(text_size::caption())).child(versus))
            .child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(facts.join(" · ")))
    }
}

/// One round of the left list: "4-2  −10   21" over the opponent.
fn round_entry(i: usize, r: &TimelineRound, active: bool, cx: &App) -> Stateful<Div> {
    let tk = tokens(cx);
    let (_, color) = outcome_text(r.outcome, cx);
    let lost = r.health_lost();
    v_flex()
        .id(SharedString::from(format!("pm-round-{i}")))
        .flex_none()
        .px(px(8.))
        .py(px(4.))
        .rounded(px(radius::MD))
        .border_l_2()
        .border_color(color)
        .cursor_pointer()
        .when(active, |d| d.bg(tk.selected))
        .when(!active, |d| d.hover(|s| s.bg(tk.hover)))
        .child(
            h_flex()
                .justify_between()
                .text_size(px(text_size::caption()))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(r.label.clone()))
                .child(h_flex().gap(px(6.)).children((lost > 0).then(|| div().text_color(tk.danger).child(format!("−{lost}")))).child(div().child(format!("{} máu", r.health)))),
        )
        .child(div().truncate().text_size(px(text_size::micro())).text_color(tk.text_tertiary).child(if r.pvp { r.opponent_name().to_string() } else { "Quái".into() }))
}

/// Damage per champion as bars scaled to the list's highest and split by damage type; the tooltip
/// has every number.
fn damage_list(snapshot: &MetaSnapshot, title: &'static str, key: &str, rows: &[UnitDamage], cx: &App) -> Div {
    let tk = tokens(cx);
    let most = rows.iter().map(|d| d.total).max().unwrap_or(0).max(1) as f32;
    let body = if rows.is_empty() {
        div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child("MetaTFT không ghi sát thương vòng này.").into_any_element()
    } else {
        v_flex()
            .gap(px(3.))
            .children(rows.iter().enumerate().map(|(i, d)| {
                let tip = format!(
                    "{}\nVật lý {} · Phép {} · Chuẩn {}\nChặn {} · Hồi máu + lá chắn {}",
                    snapshot.unit_name(&d.unit),
                    d.physical,
                    d.magic,
                    d.true_damage,
                    d.blocked,
                    d.healed
                );
                let parts = [d.physical, d.magic, d.true_damage].into_iter().zip(DAMAGE_TYPES).map(|(n, (_, color))| div().flex_none().h_full().bg(rgb(color)).w(relative(n as f32 / most)));
                h_flex()
                    .id(SharedString::from(format!("pm-dmg-{key}-{i}")))
                    .items_center()
                    .gap(px(8.))
                    .child(game_icon(snapshot, IconKind::Champion, &d.unit, 22., cx))
                    .child(div().flex_1().min_w_0().h(px(8.)).rounded(px(4.)).overflow_hidden().flex().bg(tk.track).children(parts))
                    .child(div().flex_none().w(px(44.)).text_size(px(text_size::caption())).child(compact(d.total)))
                    .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            }))
            .into_any_element()
    };
    let legend = (!rows.is_empty()).then(|| {
        h_flex().gap(px(10.)).children(DAMAGE_TYPES.map(|(name, color)| {
            h_flex().items_center().gap(px(4.)).child(div().size(px(8.)).rounded(px(2.)).bg(rgb(color))).child(div().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(name))
        }))
    });
    v_flex().gap(px(6.)).child(h_flex().flex_wrap().justify_between().items_center().child(section_label(title, cx)).children(legend)).child(body)
}

/// One shop: five champions, bought ones ringed, the rest dimmed.
fn shop_row(snapshot: &MetaSnapshot, i: usize, slots: &[ShopSlot], cx: &App) -> Div {
    let tk = tokens(cx);
    h_flex().gap(px(3.)).p(px(4.)).rounded(px(radius::MD)).bg(tk.fill_secondary).children(slots.iter().enumerate().map(|(s, slot)| {
        div()
            .p(px(1.))
            .rounded(px(radius::MD + 1.))
            .border_2()
            .border_color(if slot.bought { tk.accent_text } else { transparent_black() })
            .when(!slot.bought, |d| d.opacity(0.5))
            .child(game_icon_card(snapshot, IconKind::Champion, &slot.unit, SHOP_PX, &format!("round-shop-{i}-{s}"), cx))
    }))
}
