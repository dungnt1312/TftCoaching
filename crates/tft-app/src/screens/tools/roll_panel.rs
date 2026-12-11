//! "Xác suất roll ra tướng": champion picker, pool inputs and the probability read-out
//! (maths in `tft_core::shop_odds_calculator`).

use super::fields::{Field, stepper};
use crate::comp_view_parts::{card, cost_color, search_box, section_label};
use crate::design_tokens::{text_size, tokens};
use crate::game_icons::{IconKind, game_icon};
use crate::screens::tools_screen::ToolsScreen;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::shop_odds_calculator::{POOL_COPIES, RollOutcome, RollScenario, complete_chance, roll_distribution};

/// Gold presets of the comparison table.
const GOLD_PRESETS: [u32; 4] = [10, 20, 30, 50];
/// Most champion icons shown in the picker.
const MAX_PICKS: usize = 42;

/// Probability as "12.3%", with "<0.1%" / "100%" at the ends.
fn pct_text(p: f64) -> String {
    if p >= 0.9995 {
        "100%".into()
    } else if p <= 0.0 {
        "0%".into()
    } else if p < 0.0005 {
        "<0.1%".into()
    } else {
        format!("{:.1}%", p * 100.)
    }
}

/// Scenario for the picked champion at `gold` (None when nothing is picked or cost is outside 1..=5).
pub fn scenario(this: &ToolsScreen, gold: u32) -> Option<RollScenario> {
    let cost = this.target_cost()?;
    let v = |f: Field| this.values[f.index()];
    // Keep the pool inputs consistent: copies held <= copies of the champion, other champions'
    // taken copies <= their total copies.
    let copies = POOL_COPIES[cost - 1];
    let champs = this.champs_per_cost[cost - 1];
    let mine = v(Field::Mine).min(copies);
    let others = v(Field::Others).min(copies - mine);
    Some(RollScenario {
        level: v(Field::Level) as usize,
        cost,
        champs_of_cost: champs,
        mine,
        others,
        other_taken: v(Field::OtherTaken).min(champs.saturating_sub(1) * copies),
        gold,
    })
}

fn picker(this: &ToolsScreen, snapshot: &MetaSnapshot, cx: &mut Context<ToolsScreen>) -> Div {
    let tk = tokens(cx);
    let hits: Vec<_> = this.pool.iter().filter(|e| e.key.matches(&this.query)).collect();
    let more = hits.len().saturating_sub(MAX_PICKS);
    let cells = hits.into_iter().take(MAX_PICKS).map(|e| {
        let (id, tip) = (e.id.clone(), SharedString::from(format!("{} · {} vàng", e.name, e.cost)));
        let selected = this.target.as_deref() == Some(e.id.as_str());
        div()
            .id(SharedString::from(format!("tools-pick-{}", e.id)))
            .flex_none()
            .p(px(2.))
            .rounded(px(8.))
            .border_2()
            .border_color(if selected { tk.accent_text } else { gpui_kit::transparent_black() })
            .cursor_pointer()
            .hover(|s| s.bg(tk.fill_pressed))
            .child(game_icon(snapshot, IconKind::Champion, &e.id, 38., cx))
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            .on_click(cx.listener(move |this, _, _, cx| this.select(id.clone(), cx)))
    });
    v_flex()
        .gap(px(8.))
        .child(search_box(&this.search, Some(320.), cx))
        .child(h_flex().flex_wrap().gap(px(2.)).children(cells))
        .when(more > 0, |d| d.child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(format!("… và {more} tướng nữa, gõ tên để lọc"))))
}

fn stat(label: &str, value: String, cx: &App) -> Div {
    let tk = tokens(cx);
    v_flex()
        .flex_none()
        .min_w(px(96.))
        .p(px(8.))
        .gap(px(2.))
        .rounded(px(8.))
        .bg(tk.fill_secondary)
        .child(div().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(label.to_string()))
        .child(div().text_size(px(text_size::headline())).font_weight(FontWeight::BOLD).child(value))
}

fn table_row(cells: [String; 6], header: bool, cx: &App) -> Div {
    let tk = tokens(cx);
    h_flex().items_center().py(px(3.)).children(cells.into_iter().enumerate().map(|(i, c)| {
        div()
            .w(px(if i == 0 { 70. } else { 84. }))
            .flex_none()
            .when(i > 0, |d| d.text_center())
            .when(header, |d| d.text_size(px(text_size::caption())).text_color(tk.text_secondary))
            .when(!header && i == 0, |d| d.font_weight(FontWeight::SEMIBOLD))
            .child(c)
    }))
}

fn gold_table(this: &ToolsScreen, cx: &App) -> Div {
    let head = table_row(["Vàng", "Số roll", "≥ 1 bản", "≥ 2 bản", "≥ 3 bản", "Kỳ vọng"].map(String::from), true, cx);
    let rows = GOLD_PRESETS.iter().filter_map(|&g| {
        let o = roll_distribution(&scenario(this, g)?);
        Some(table_row([g.to_string(), o.rolls.to_string(), pct_text(o.at_least(1)), pct_text(o.at_least(2)), pct_text(o.at_least(3)), format!("{:.2}", o.expected())], false, cx))
    });
    v_flex().child(head).children(rows)
}

fn results(this: &ToolsScreen, o: &RollOutcome, cx: &App) -> Div {
    let have = this.values[Field::Mine.index()];
    let mut stats = vec![
        stat("Kỳ vọng", format!("{:.2} bản", o.expected()), cx),
        stat("Ra ≥ 1 bản", pct_text(o.at_least(1)), cx),
        stat("Ra ≥ 2 bản", pct_text(o.at_least(2)), cx),
        stat("Ra ≥ 3 bản", pct_text(o.at_least(3)), cx),
        stat(&format!("Đủ 2★ (3 bản, có {have})"), pct_text(complete_chance(o, have, 3)), cx),
        stat(&format!("Đủ 3★ (9 bản, có {have})"), pct_text(complete_chance(o, have, 9)), cx),
    ];
    let rolls = o.rolls;
    v_flex()
        .gap(px(8.))
        .child(section_label(format!("Với {} vàng = {rolls} lần roll", this.values[Field::Gold.index()]), cx))
        .child(h_flex().flex_wrap().gap(px(8.)).children(stats.drain(..)))
        .child(section_label("So sánh theo lượng vàng", cx))
        .child(gold_table(this, cx))
}

/// The whole "Xác suất roll ra tướng" card.
pub fn roll_card(this: &ToolsScreen, snapshot: &MetaSnapshot, cx: &mut Context<ToolsScreen>) -> Stateful<Div> {
    let tk = tokens(cx);
    let selected = this.target.as_ref().zip(this.target_cost());
    let header = match &selected {
        Some((id, cost)) => h_flex()
            .items_center()
            .gap(px(10.))
            .child(game_icon(snapshot, IconKind::Champion, id, 40., cx))
            .child(div().font_weight(FontWeight::BOLD).text_size(px(text_size::headline())).child(snapshot.unit_name(id)))
            .child(div().text_color(cost_color(*cost as u8)).font_weight(FontWeight::SEMIBOLD).child(format!("{cost} vàng"))),
        None => h_flex().text_color(tk.text_secondary).child(match this.target.is_some() {
            true => "Tướng này không nằm trong shop thường (cơ chế riêng của mùa) nên chưa tính được.",
            false => "Chọn một tướng để tính xác suất roll.",
        }),
    };
    let body = scenario(this, this.values[Field::Gold.index()]).map(|s| {
        let o = roll_distribution(&s);
        let pool_note = format!(
            "Trong pool còn {} bản của tướng này / {} bản cùng giá. Mô hình: mỗi shop 5 ô, mua hết bản gặp; chưa tính vàng mua tướng.",
            tft_core::shop_odds_calculator::POOL_COPIES[s.cost - 1].saturating_sub(s.mine + s.others),
            (s.champs_of_cost * tft_core::shop_odds_calculator::POOL_COPIES[s.cost - 1]).saturating_sub(s.mine + s.others + s.other_taken),
        );
        v_flex().gap(px(10.)).child(results(this, &o, cx)).child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(pool_note))
    });
    card("tools-roll-card", false, cx)
        .child(crate::ui::ui_layout::section_title("Xác suất roll ra tướng", None, cx))
        .child(picker(this, snapshot, cx))
        .child(header)
        .child(
            h_flex()
                .flex_wrap()
                .gap_x(px(28.))
                .gap_y(px(8.))
                .children([Field::Level, Field::Gold, Field::Mine, Field::Others, Field::OtherTaken].map(|f| stepper(this, f, cx))),
        )
        .when_some(body, |d, b| d.child(b))
}
