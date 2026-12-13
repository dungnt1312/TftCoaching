//! Query bar: one removable chip per condition (click "Có" / "Không có" to flip it, a unit chip body
//! to cycle its star level) followed by the "+ Tướng / Trang bị / Tộc hệ / Cấp" buttons that open
//! the picker and "Bộ lọc đã lưu" (bookmarks).

use super::super::ExplorerScreen;
use super::explorer_actions::Cond;
use super::explorer_condition_labels::{trait_tier, unit_detail};
use super::explorer_picker::PickerKind;
use crate::design_tokens::{radius, text_size, tokens};
use crate::game_icons::{IconKind, game_icon};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, button_icon, ui_button};
use gpui_kit::component::h_flex;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;

impl ExplorerScreen {
    /// Chip shell: "Có / Không có" switch (`excluded`, None = no switch), `body` (optionally
    /// clickable) + a × that removes the condition.
    fn chip(&self, id: String, body: Div, excluded: Option<bool>, cycle_unit: Option<usize>, cond: Cond, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let switch = excluded.map(|excluded| {
            let (text, color) = if excluded { ("Không có", tk.danger) } else { ("Có", tk.text_secondary) };
            div()
                .id(SharedString::from(format!("explorer-chip-not-{id}")))
                .flex_none()
                .pl(px(8.))
                .py(px(6.))
                .cursor_pointer()
                .text_size(px(text_size::caption()))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(color)
                .hover(|s| s.text_color(tk.accent_text))
                .child(text)
                .tooltip(move |window, cx| Tooltip::new(if excluded { "Bấm để đổi thành: có" } else { "Bấm để đổi thành: không có" }).build(window, cx))
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_excluded(cond, cx)))
        });
        let body = body.id(SharedString::from(format!("explorer-chip-{id}"))).flex().items_center().gap(px(6.)).pl(px(6.)).pr(px(4.)).py(px(3.));
        let body = match cycle_unit {
            Some(index) => body.cursor_pointer().on_click(cx.listener(move |this, _, _, cx| this.cycle_unit_star(index, cx))).into_any_element(),
            None => body.into_any_element(),
        };
        h_flex()
            .items_center()
            .rounded(px(radius::MD))
            .border_1()
            .border_color(if excluded == Some(true) { tk.danger } else { tk.border_strong })
            .bg(tk.fill_secondary)
            .text_size(px(text_size::body()))
            .children(switch)
            .child(body)
            .child(
                div()
                    .id(SharedString::from(format!("explorer-chip-x-{id}")))
                    .flex()
                    .items_center()
                    .px(px(5.))
                    .py(px(6.))
                    .cursor_pointer()
                    .text_color(tk.text_secondary)
                    .hover(|s| s.text_color(tk.danger))
                    .child(button_icon("x", 12.))
                    .on_click(cx.listener(move |this, _, _, cx| this.remove(cond, cx))),
            )
    }

    fn render_chips(&self, snapshot: &MetaSnapshot, cx: &mut Context<Self>) -> Vec<Div> {
        let tk = tokens(cx);
        let sub = |text: String| div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(text);
        let mut chips = Vec::new();
        for (i, u) in self.query.units.iter().enumerate() {
            let mut star = unit_detail(u);
            if star.is_empty() {
                star = "★ bất kỳ".into();
            }
            let body = h_flex()
                .child(game_icon(snapshot, IconKind::Champion, &u.id, 24., cx))
                .child(snapshot.unit_name(&u.id))
                .child(div().text_size(px(text_size::caption())).text_color(rgb(0xf5c542)).child(star));
            chips.push(self.chip(format!("unit-{}", u.id), body, Some(u.excluded), Some(i), Cond::Unit(i), cx));
        }
        for (i, it) in self.query.items.iter().enumerate() {
            let on = it.on_unit.as_ref().map(|u| format!("trên {}", snapshot.unit_name(u)));
            let copies = (it.count > 1).then(|| format!("×{}", it.count));
            let body = h_flex().child(game_icon(snapshot, IconKind::Item, &it.item, 24., cx)).child(snapshot.item_name(&it.item)).children(copies.map(&sub)).children(on.map(&sub));
            chips.push(self.chip(format!("item-{i}-{}", it.item), body, Some(it.excluded), None, Cond::Item(i), cx));
        }
        for (i, t) in self.query.traits.iter().enumerate() {
            let body = h_flex().child(game_icon(snapshot, IconKind::Trait, &t.id, 24., cx)).child(snapshot.trait_name(&t.id)).child(sub(trait_tier(snapshot, t)));
            chips.push(self.chip(format!("trait-{}", t.id), body, Some(t.excluded), None, Cond::Trait(i), cx));
        }
        if let Some(level) = self.query.level {
            chips.push(self.chip("level".into(), h_flex().child(format!("Cấp {level}")), None, None, Cond::Level, cx));
        }
        chips
    }

    fn add_button(&self, id: &'static str, label: &'static str, kind: PickerKind, cx: &mut Context<Self>) -> Stateful<Div> {
        let active = self.picker.as_ref().is_some_and(|p| p.kind == kind);
        let variant = if active { ButtonVariant::Selected } else { ButtonVariant::Secondary };
        ui_button(id, variant, ButtonSize::Sm, false, false, cx)
            .child(button_icon("plus", 12.))
            .child(label)
            .on_click(cx.listener(move |this, _, window, cx| this.open_picker(kind, window, cx)))
    }

    pub(crate) fn render_query_bar(&self, snapshot: &MetaSnapshot, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let chips = self.render_chips(snapshot, cx);
        let bookmarks_variant = if self.bookmarks_open { ButtonVariant::Selected } else { ButtonVariant::Secondary };
        let bookmarks = ui_button("ex-bookmarks", bookmarks_variant, ButtonSize::Sm, false, false, cx)
            .child(button_icon("folder", 13.))
            .child("Bộ lọc đã lưu")
            .on_click(cx.listener(|this, _, _, cx| this.toggle_bookmarks(cx)));
        h_flex()
            .items_center()
            .flex_wrap()
            .gap(px(8.))
            .children(chips)
            .when(self.query.is_empty(), |d| d.child(div().text_size(px(text_size::body())).text_color(tk.text_secondary).child("Chưa chọn điều kiện: đang xem toàn bộ trận.")))
            .child(self.add_button("ex-add-unit", "Tướng", PickerKind::Unit, cx))
            .child(self.add_button("ex-add-item", "Trang bị", PickerKind::Item, cx))
            .child(self.add_button("ex-add-trait", "Tộc hệ", PickerKind::Trait, cx))
            .child(self.add_button("ex-add-level", "Cấp", PickerKind::Level, cx))
            .child(bookmarks)
            .when(!self.query.is_empty(), |d| {
                d.child(ui_button("ex-clear", ButtonVariant::Ghost, ButtonSize::Sm, false, false, cx).child(crate::ui::ui_button::button_icon("trash", 13.)).child("Xoá hết").on_click(cx.listener(|this, _, _, cx| this.clear_query(cx))))
            })
    }
}
