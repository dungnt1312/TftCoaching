//! Slim "Đang lọc:" row of the "Đội hình" hub: one removable chip per active criterion, shown
//! whether or not the "Bộ lọc" panel is open.

use super::detail_widgets::levelling_label;
use super::filter_chip_widgets::chip;
use super::quick_filter_state::active_count;
use crate::design_tokens::{radius, text_size, tokens};
use crate::game_icons::{IconKind, game_icon};
use crate::screens::comps_screen::CompsScreen;
use gpui_kit::component::h_flex;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::*;
use tft_core::comp_quick_filter::{CompQuickFilter, UnlockFilter};
use tft_core::meta_snapshot::MetaSnapshot;

impl CompsScreen {
    /// Slim row of removable chips for every active criterion + "Xóa lọc"; `None` when no filter.
    pub(crate) fn render_active_filters(&self, snapshot: &MetaSnapshot, cx: &mut Context<Self>) -> Option<Div> {
        let q = &self.quick;
        if active_count(q) == 0 {
            return None;
        }
        let tk = tokens(cx);
        let unlock = match q.unlock {
            UnlockFilter::NoLocked => Some("Không cần mở khóa"),
            UnlockFilter::HasLocked => Some("Có tướng mở khóa"),
            UnlockFilter::Any => None,
        }
        .map(|label| self.value_chip("unlock", label.to_string(), cx, |f| f.unlock = UnlockFilter::Any));
        let mut row = h_flex().flex_wrap().items_center().gap(px(6.)).child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child("Đang lọc:"));
        for &tier in &q.tiers {
            row = row.child(self.value_chip(&format!("tier-{}", tier.letter()), format!("Hạng {}", tier.letter()), cx, move |f| f.tiers.retain(|t| *t != tier)));
        }
        for plan in &q.levelling {
            let target = plan.clone();
            row = row.child(self.value_chip(&format!("plan-{plan}"), levelling_label(plan), cx, move |f| f.levelling.retain(|l| l != &target)));
        }
        for &d in &q.difficulty {
            row = row.child(self.value_chip(&format!("diff-{d:?}"), format!("Độ khó: {}", d.label()), cx, move |f| f.difficulty.retain(|x| *x != d)));
        }
        row = row.children(unlock);
        for id in &q.components {
            let target = id.clone();
            row = row.child(self.seed_chip(snapshot, IconKind::Item, 'c', id, cx, move |f| f.components.retain(|x| x != &target)));
        }
        for id in &q.units {
            let target = id.clone();
            row = row.child(self.seed_chip(snapshot, IconKind::Champion, 'u', id, cx, move |f| f.units.retain(|x| x != &target)));
        }
        for id in &q.traits {
            let target = id.clone();
            row = row.child(self.seed_chip(snapshot, IconKind::Trait, 't', id, cx, move |f| f.traits.retain(|x| x != &target)));
        }
        for id in &q.items {
            let target = id.clone();
            row = row.child(self.seed_chip(snapshot, IconKind::Item, 'i', id, cx, move |f| f.items.retain(|x| x != &target)));
        }
        for id in &q.augments {
            let target = id.clone();
            row = row.child(self.seed_chip(snapshot, IconKind::Augment, 'a', id, cx, move |f| f.augments.retain(|x| x != &target)));
        }
        Some(row.child(
            div()
                .id("qf-clear")
                .cursor_pointer()
                .text_size(px(text_size::caption()))
                .text_color(tk.accent_text)
                .hover(|s| s.text_color(tk.text))
                .child("Xóa lọc")
                .on_click(cx.listener(|this, _, _, cx| this.edit_quick_filter(cx, |f| *f = CompQuickFilter::default()))),
        ))
    }

    /// Removable text chip of one tier / levelling / difficulty / unlock criterion.
    fn value_chip(&self, id: &str, label: String, cx: &mut Context<Self>, remove: impl Fn(&mut CompQuickFilter) + 'static) -> Stateful<Div> {
        chip(SharedString::from(format!("qf-active-{id}")), label, true, cx)
            .child(crate::ui::ui_button::button_icon("close", 11.))
            .on_click(cx.listener(move |this, _, _, cx| this.edit_quick_filter(cx, |f| remove(f))))
    }

    /// Removable chip (icon + name + ✕) of one unit / trait / item / component criterion.
    fn seed_chip(&self, snapshot: &MetaSnapshot, kind: IconKind, tag: char, id: &str, cx: &mut Context<Self>, remove: impl Fn(&mut CompQuickFilter) + 'static) -> Stateful<Div> {
        let tk = tokens(cx);
        let name = super::quick_filter_picker::pick_name(snapshot, kind, id);
        h_flex()
            .id(SharedString::from(format!("qf-seed-{tag}-{id}")))
            .flex_none()
            .items_center()
            .gap(px(5.))
            .pl(px(3.))
            .pr(px(8.))
            .h(px(24.))
            .rounded(px(radius::MD))
            .border_1()
            .border_color(tk.accent_text)
            .bg(tk.selected)
            .cursor_pointer()
            .hover(|s| s.bg(tk.fill_pressed))
            .text_size(px(text_size::caption()))
            .child(game_icon(snapshot, kind, id, 18., cx))
            .child(name)
            .child(crate::ui::ui_button::button_icon("close", 11.))
            .tooltip(|window, cx| Tooltip::new("Bấm để bỏ lọc này").build(window, cx))
            .on_click(cx.listener(move |this, _, _, cx| this.edit_quick_filter(cx, |f| remove(f))))
    }
}
