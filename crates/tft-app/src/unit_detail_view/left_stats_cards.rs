//! Stat cards under the portrait: "<Tướng> – chỉ số" (avg place and pick rate with change vs the
//! previous patch), "Vị trí" (where it stands + hex heat map), "Phân bố sao" and "Phân bố số đồ".

use super::UnitDetailView;
use super::widgets::{card, card_title, delta_color, hex_heat_map, muted, signed};
use crate::design_tokens::{text_size, tokens};
use crate::format_helpers::{avg_place, pct1};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::unit_detail_stats::{PositionHint, ShareRow, UnitDetailData};

fn position_sentence(name: &str, hint: PositionHint) -> String {
    let place = match hint {
        PositionHint::Back => "hàng sau cùng",
        PositionHint::BackMiddle => "hàng giữa phía sau",
        PositionHint::FrontMiddle => "hàng giữa phía trước",
        PositionHint::Front => "hàng đầu (tiền tuyến)",
        PositionHint::Undetermined => return format!("{name} chưa có vị trí đứng cố định."),
    };
    format!("{name} nên đứng ở {place}.")
}

/// One big number with its label and the change vs the previous patch underneath.
fn big_stat(value: String, color: Hsla, label: &str, change: Option<(String, Hsla)>, vs: Option<&str>, cx: &App) -> Div {
    let tk = tokens(cx);
    h_flex()
        .items_center()
        .justify_between()
        .child(v_flex().child(div().text_size(px(22.)).font_weight(FontWeight::BOLD).text_color(color).child(value)).child(muted(label.to_string(), cx)))
        .children(change.map(|(text, c)| {
            v_flex()
                .items_end()
                .child(div().text_size(px(text_size::body())).font_weight(FontWeight::SEMIBOLD).text_color(c).child(text))
                .children(vs.map(|v| div().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(format!("so với {v}"))))
        }))
}

/// Rows "label | bar | avg place · share".
fn distribution(title: &str, rows: &[ShareRow], label: impl Fn(u8) -> String, cx: &App) -> Div {
    let tk = tokens(cx);
    card(cx).child(card_title(title.to_string(), cx)).children(rows.iter().map(|r| {
        h_flex()
            .items_center()
            .gap(px(8.))
            .child(div().w(px(40.)).flex_none().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(label(r.key)))
            .child(div().flex_1().h(px(14.)).rounded(px(3.)).bg(tk.fill_secondary).child(div().h_full().w(relative(r.share as f32)).rounded(px(3.)).bg(tk.fb_blue)))
            .child(
                v_flex()
                    .w(px(64.))
                    .flex_none()
                    .items_end()
                    .child(div().text_size(px(text_size::caption())).font_weight(FontWeight::SEMIBOLD).text_color(delta_color(r.avg_place - 4.5, cx)).child(avg_place(r.avg_place)))
                    .child(div().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(pct1(r.share))),
            )
    }))
}

impl UnitDetailView {
    pub(super) fn stat_cards(&self, snapshot: &MetaSnapshot, data: Option<&UnitDetailData>, cx: &App) -> Div {
        let tk = tokens(cx);
        let name = snapshot.unit_name(&self.unit);
        // Headline numbers: the page's own data, else the snapshot's table row.
        let fallback = snapshot.unit_stats.iter().find(|s| s.id == self.unit).map(|s| s.stats.avg_place);
        let avg = data.map(|d| d.avg_place).filter(|a| *a > 0.).or(fallback);
        let delta = data.and_then(|d| d.delta.as_ref());
        let vs = delta.map(|d| d.vs_patch.as_str());
        let mut stats = card(cx).child(card_title(format!("Chỉ số của {name}"), cx));
        match avg {
            Some(a) => {
                let change = delta.map(|d| (signed(d.avg_place), delta_color(d.avg_place * 5., cx)));
                stats = stats.child(big_stat(avg_place(a), delta_color(a - 4.3, cx), "Hạng TB", change, vs, cx));
            }
            None => stats = stats.child(muted(if data.is_none() { "Đang tải số liệu…" } else { "Chưa có số liệu." }, cx)),
        }
        if let Some(pick) = data.and_then(|d| d.pick_rate) {
            // Pick-rate change is in copies per game: the more the better, so green when positive.
            let change = delta.map(|d| (signed(d.pick_rate), delta_color(-d.pick_rate * 5., cx)));
            stats = stats.child(big_stat(format!("{pick:.2}"), tk.text, "Tỉ lệ chọn", change, vs, cx));
        }
        let position = card(cx).child(card_title("Vị trí", cx)).child(match data.and_then(|d| d.position) {
            Some(hint) => muted(position_sentence(&name, hint), cx),
            None => muted("Chưa có dữ liệu vị trí.", cx),
        });
        let position = match data.filter(|d| !d.cells.is_empty()) {
            Some(d) => position.child(div().flex().justify_center().child(hex_heat_map(&d.cells, 30., false, cx))),
            None => position,
        };
        let mut col = v_flex().gap(px(12.)).child(stats).child(position);
        if let Some(d) = data {
            if !d.stars.is_empty() {
                col = col.child(distribution("Phân bố sao", &d.stars, |k| format!("{k}★"), cx));
            }
            if !d.num_items.is_empty() {
                col = col.child(distribution("Phân bố số đồ", &d.num_items, |k| format!("{k} đồ"), cx));
            }
        }
        col
    }
}

#[cfg(test)]
mod tests {
    use super::{PositionHint, position_sentence};

    #[test]
    fn position_sentence_names_the_row() {
        assert_eq!(position_sentence("Rakan", PositionHint::FrontMiddle), "Rakan nên đứng ở hàng giữa phía trước.");
        assert!(position_sentence("Rakan", PositionHint::Undetermined).contains("chưa có vị trí"));
    }
}
