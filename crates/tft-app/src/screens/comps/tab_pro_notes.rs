//! "Lõi & Ghi chú pro": recommended augments table, then pro-player guides for the comp (notes kept in English as written, unlock chips,
//! the pro's board with items, variations). The notes alone are also a card of the "Triển khai" tab
//! (`render_pro_tips_card`), where they are seen without opening this tab.

use super::comp_augments_view::{augment_source_note, augment_table};
use super::detail_widgets::{muted, section, wrap_row};
use super::detail_tabs::DetailTab;
use crate::design_tokens::{radius, text_size, tokens};
use crate::game_icons::{IconKind, game_icon_card};
use super::comp_detail_view::CompDetailView;
use crate::ui::ui_button::{ButtonSize, ButtonVariant, ui_button};
use crate::ui::ui_layout::{section_title, ui_card};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use tft_core::comp_details::CompDetails;
use tft_core::comp_pro_guides::{ProGuide, ProUnit};
use tft_core::meta_snapshot::MetaSnapshot;

/// Note lines of a guide, then those only its variations have, each once with the variation's
/// title ("Lvl 9 Alune").
fn guide_tips(g: &ProGuide) -> Vec<(Option<&str>, &str)> {
    let mut tips: Vec<(Option<&str>, &str)> = g.notes.iter().map(|n| (None, n.as_str())).collect();
    for v in &g.variations {
        for note in &v.notes {
            if !tips.iter().any(|(_, seen)| *seen == note.as_str()) {
                tips.push((Some(v.title.as_str()).filter(|t| !t.is_empty()), note.as_str()));
            }
        }
    }
    tips
}

impl CompDetailView {
    /// "Ghi chú & mẹo từ pro" of the "Triển khai" tab: per guide its title, what the pro unlocks and
    /// the note lines. `None` when no guide says anything.
    pub(crate) fn render_pro_tips_card(&self, d: &CompDetails, cx: &mut Context<Self>) -> Option<Div> {
        let tk = tokens(cx);
        let guides: Vec<Div> = d
            .pro_guides
            .iter()
            .filter_map(|g| {
                let tips = guide_tips(g);
                if tips.is_empty() && g.unlocks.is_empty() {
                    return None;
                }
                let line = |label: Option<String>, text: String| {
                    h_flex()
                        .items_start()
                        .gap(px(6.))
                        .text_size(px(text_size::body()))
                        .child(div().flex_none().text_color(tk.accent_text).child("•"))
                        .children(label.map(|l| div().flex_none().font_weight(FontWeight::SEMIBOLD).text_color(tk.text_secondary).child(format!("{l}:"))))
                        .child(div().flex_1().min_w_0().child(text))
                };
                let by = [g.title.as_str(), g.author.as_str(), g.updated.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
                Some(
                    v_flex()
                        .flex_1()
                        .min_w(px(280.))
                        .gap(px(6.))
                        .child(muted(by, cx))
                        .children((!g.unlocks.is_empty()).then(|| line(Some("Mở khóa".into()), g.unlocks.join(", "))))
                        .children(tips.into_iter().map(|(title, text)| line(title.map(str::to_string), text.to_string()))),
                )
            })
            .collect();
        if guides.is_empty() {
            return None;
        }
        let more = ui_button("comp-pro-notes-more", ButtonVariant::Secondary, ButtonSize::Sm, false, false, cx).child("Xem đội hình của pro").on_click(cx.listener(|this, _, _, cx| {
            this.tab = DetailTab::ProNotes;
            cx.notify();
        }));
        Some(
            ui_card(cx)
                .flex_none()
                .child(h_flex().justify_between().items_center().gap(px(8.)).child(section_title("Ghi chú & mẹo từ pro", Some("MetaTFT, tiếng Anh".into()), cx)).child(more))
                .child(h_flex().flex_wrap().items_start().gap_x(px(24.)).gap_y(px(12.)).children(guides)),
        )
    }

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

#[cfg(test)]
mod tests {
    use super::guide_tips;
    use tft_core::comp_pro_guides::{ProGuide, ProVariation};

    #[test]
    fn variation_notes_follow_the_guides_own_and_are_not_repeated() {
        let variation = |title: &str| ProVariation { title: title.into(), notes: vec!["Teemo1 > Ziggs3".into()], units: Vec::new() };
        let g = ProGuide { notes: vec!["Hold Olaf".into()], variations: vec![variation("Lvl 7"), variation("Lvl 8")], ..Default::default() };
        assert_eq!(guide_tips(&g), [(None, "Hold Olaf"), (Some("Lvl 7"), "Teemo1 > Ziggs3")]);
        assert!(guide_tips(&ProGuide::default()).is_empty());
    }
}
