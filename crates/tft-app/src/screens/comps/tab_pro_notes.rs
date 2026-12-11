//! "Lõi & Ghi chú pro": recommended augments table, then pro-player guides for the comp (notes kept in English as written, unlock chips,
//! the pro's board with items, variations). Same content as the playbook modal's pro-notes card.

use super::comp_augments_view::{augment_source_note, augment_table};
use super::detail_widgets::{muted, section, wrap_row};
use crate::design_tokens::{radius, text_size, tokens};
use crate::game_icons::{IconKind, game_icon_card};
use super::comp_detail_view::CompDetailView;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use tft_core::comp_details::CompDetails;
use tft_core::comp_pro_guides::{ProGuide, ProUnit};
use tft_core::meta_snapshot::MetaSnapshot;

impl CompDetailView {
    pub(crate) fn render_pro_notes_tab(&self, snapshot: &MetaSnapshot, d: &CompDetails, cx: &mut Context<Self>) -> Div {
        let mut root = v_flex().flex_none().gap(px(16.));
        if !d.augments.is_empty() {
            root = root.child(
                section("Lõi khuyên dùng", cx)
                    .gap(px(6.))
                    .child(augment_source_note(cx))
                    .child(augment_table(snapshot, &d.augments, "proaug", cx)),
            );
        }
        if d.pro_guides.is_empty() {
            return root.child(muted("MetaTFT chưa có ghi chú của pro cho đội hình này.", cx));
        }
        root = root.child(muted("Hướng dẫn từ người chơi cao thủ trên MetaTFT (tiếng Anh).", cx));
        root.children(d.pro_guides.iter().enumerate().map(|(i, g)| guide_block(snapshot, g, i, cx)))
    }
}

fn guide_block(snapshot: &MetaSnapshot, g: &ProGuide, idx: usize, cx: &App) -> Div {
    let tk = tokens(cx);
    let head = if g.title.is_empty() { "Hướng dẫn".to_string() } else { g.title.clone() };
    let mut by = Vec::new();
    if !g.author.is_empty() {
        by.push(format!("bởi {}", g.author));
    }
    if !g.updated.is_empty() {
        by.push(format!("cập nhật {}", g.updated));
    }
    let mut b = v_flex()
        .flex_none()
        .gap(px(8.))
        .p(px(12.))
        .rounded(px(radius::MD))
        .border_1()
        .border_color(tk.border)
        .child(div().font_weight(FontWeight::BOLD).child(head))
        .child(muted(by.join(" · "), cx));
    if !g.unlocks.is_empty() {
        b = b.child(section("Mở khóa (pro)", cx).child(wrap_row(6.).children(g.unlocks.iter().map(|u| {
            div()
                .flex_none()
                .px(px(8.))
                .py(px(3.))
                .rounded(px(radius::MD))
                .border_1()
                .border_color(tk.accent_text)
                .text_size(px(text_size::caption()))
                .text_color(tk.accent_text)
                .child(u.clone())
        }))));
    }
    if !g.notes.is_empty() {
        b = b.child(note_lines(&g.notes, cx));
    }
    if !g.board.is_empty() {
        b = b.child(section("Đội hình của pro", cx).child(units_row(snapshot, &g.board, &format!("pro{idx}-board"), cx)));
    }
    if !g.variations.is_empty() {
        b = b.child(section(&format!("Biến thể ({})", g.variations.len()), cx).gap(px(8.)).children(g.variations.iter().enumerate().map(|(j, v)| {
            v_flex()
                .gap(px(4.))
                .pl(px(10.))
                .border_l_2()
                .border_color(tk.border)
                .child(div().text_size(px(text_size::caption())).font_weight(FontWeight::SEMIBOLD).child(v.title.clone()))
                .child(units_row(snapshot, &v.units, &format!("pro{idx}-var{j}"), cx))
                .child(note_lines(&v.notes, cx))
        })));
    }
    b
}

fn note_lines(lines: &[String], cx: &App) -> Div {
    v_flex().gap(px(3.)).children(lines.iter().map(|l| {
        h_flex()
            .items_start()
            .gap(px(6.))
            .child(div().flex_none().text_color(tokens(cx).text_secondary).child("•"))
            .child(div().flex_1().min_w_0().text_size(px(text_size::caption())).child(l.clone()))
    }))
}

/// Unit icons (hover cards), each with its small item icons underneath.
fn units_row(snapshot: &MetaSnapshot, units: &[ProUnit], scope: &str, cx: &App) -> Div {
    wrap_row(6.).children(units.iter().enumerate().map(|(n, u)| {
        let unit_scope = format!("{scope}-{n}");
        v_flex()
            .flex_none()
            .items_center()
            .gap(px(2.))
            .child(game_icon_card(snapshot, IconKind::Champion, &u.unit, 34., &unit_scope, cx))
            .child(h_flex().gap(px(1.)).children(u.items.iter().enumerate().map(|(k, i)| game_icon_card(snapshot, IconKind::Item, i, 15., &format!("{unit_scope}-{k}"), cx))))
    }))
}
