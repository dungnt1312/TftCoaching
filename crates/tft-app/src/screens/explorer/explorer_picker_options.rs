//! Option row of the picker: "Có / Không có" for units, items and traits, plus what each kind
//! needs (star level + item count, holder, minimum tier) or the level buttons.

use super::super::ExplorerScreen;
use super::explorer_condition_labels::item_count_label;
use super::explorer_picker::{PickerKind, PickerState};
use crate::design_tokens::{text_size, tokens};
use crate::ui::ui_layout::toggle_button;
use gpui_kit::component::h_flex;
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;

impl ExplorerScreen {
    /// Toggle that edits the open picker's options.
    fn picker_toggle(&self, id: String, label: String, active: bool, cx: &mut Context<Self>, set: impl Fn(&mut PickerState) + 'static) -> Stateful<Div> {
        toggle_button(SharedString::from(id), label, active, false, cx).on_click(cx.listener(move |this, _, _, cx| {
            if let Some(p) = &mut this.picker {
                set(p);
            }
            cx.notify();
        }))
    }

    pub(crate) fn render_picker_options(&self, snapshot: &MetaSnapshot, p: &PickerState, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let label = |t: &'static str| div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(t);
        let mut options = h_flex().items_center().flex_wrap().gap(px(6.));
        if p.kind != PickerKind::Level {
            options = options
                .child(self.picker_toggle("ex-include".into(), "Có".into(), !p.excluded, cx, |p| p.excluded = false))
                .child(self.picker_toggle("ex-exclude".into(), "Không có".into(), p.excluded, cx, |p| p.excluded = true));
        }
        match p.kind {
            PickerKind::Unit => {
                options = options.child(label("Sao:"));
                for s in 1..=3u8 {
                    let text = format!("{}{}", "★".repeat(s as usize), if p.exact_star { "" } else { "+" });
                    options = options.child(self.picker_toggle(format!("ex-star-{s}"), text, p.star == s, cx, move |p| p.star = s));
                }
                options = options.child(
                    toggle_button("ex-star-exact", "Đúng số sao", p.exact_star, true, cx).on_click(cx.listener(|this, _, _, cx| {
                        if let Some(p) = &mut this.picker {
                            p.exact_star = !p.exact_star;
                        }
                        cx.notify();
                    })),
                );
                options = options.child(label("Trang bị:"));
                for n in [None, Some(0), Some(1), Some(2), Some(3u8)] {
                    let (id, text) = match n {
                        None => ("any".to_string(), "Bất kỳ".to_string()),
                        Some(n) => (n.to_string(), item_count_label(n)),
                    };
                    options = options.child(self.picker_toggle(format!("ex-items-{id}"), text, p.items == n, cx, move |p| p.items = n));
                }
            }
            PickerKind::Trait => {
                options = options.child(label("Mốc tối thiểu:"));
                for n in 1..=4u8 {
                    options = options.child(self.picker_toggle(format!("ex-tier-{n}"), format!("Mốc {n}+"), p.tier == n, cx, move |p| p.tier = n));
                }
            }
            PickerKind::Item => {
                options = options.child(label("Trên tướng:")).child(self.picker_toggle("ex-on-any".into(), "Bất kỳ".into(), p.on_unit.is_none(), cx, |p| p.on_unit = None));
                for u in self.query.units.iter().filter(|u| !u.excluded) {
                    let id = u.id.clone();
                    let active = p.on_unit.as_deref() == Some(id.as_str());
                    options = options.child(self.picker_toggle(format!("ex-on-{id}"), snapshot.unit_name(&id), active, cx, move |p| p.on_unit = Some(id.clone())));
                }
            }
            PickerKind::Level => {
                options = options.child(label("Cấp người chơi:"));
                for lv in 5..=10u8 {
                    options = options.child(
                        toggle_button(SharedString::from(format!("ex-level-{lv}")), lv.to_string(), self.query.level == Some(lv), false, cx)
                            .on_click(cx.listener(move |this, _, _, cx| this.set_level(Some(lv), cx))),
                    );
                }
            }
        }
        options
    }
}
