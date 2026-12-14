//! Quick-filter panel of the "Đội hình" hub, opened by the toolbar's "Bộ lọc" button.
//! - Top line: Hạng / Lên cấp / Độ khó / Tướng mở khóa as joined toggles; none on = any.
//! - Below: tabs Tướng / Tộc/Hệ / Trang bị / Lõi with one search box (`quick_filter_picker.rs`).
//!
//! The active criteria also show as removable chips under the panel (`quick_filter_active_chips.rs`).

use super::detail_widgets::levelling_label;
use crate::comp_view_parts::tier_color;
use crate::design_tokens::{radius, text_size, tokens};
use crate::screens::comps_screen::CompsScreen;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::comp_quick_filter::{CompQuickFilter, UnlockFilter, levelling_plans};
use tft_core::meta_snapshot::{CompTier, Difficulty, MetaSnapshot};

/// One toggle of a joined group.
struct Segment {
    id: String,
    label: String,
    active: bool,
    /// Text colour while off (tier letters keep their own colour).
    color: Option<Hsla>,
    flip: Box<dyn Fn(&mut CompQuickFilter)>,
}

impl Segment {
    fn new(id: String, label: impl Into<String>, active: bool, flip: impl Fn(&mut CompQuickFilter) + 'static) -> Self {
        Self { id, label: label.into(), active, color: None, flip: Box::new(flip) }
    }
}

/// Adds `value`, or removes it when already there.
fn flip_value<T: PartialEq>(list: &mut Vec<T>, value: T) {
    match list.iter().position(|x| *x == value) {
        Some(pos) => drop(list.remove(pos)),
        None => list.push(value),
    }
}

impl CompsScreen {
    /// Caption + joined buttons in one outlined pill; the group wraps to the next line as a whole.
    fn segment_group(&self, caption: &'static str, segments: Vec<Segment>, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let last = segments.len().saturating_sub(1);
        let buttons: Vec<Stateful<Div>> = segments
            .into_iter()
            .enumerate()
            .map(|(i, s)| {
                let flip = s.flip;
                div()
                    .id(SharedString::from(s.id))
                    .h_full()
                    .flex()
                    .items_center()
                    .px(px(10.))
                    .when(i < last, |d| d.border_r_1().border_color(tk.border))
                    .text_size(px(text_size::caption()))
                    .font_weight(FontWeight::MEDIUM)
                    .cursor_pointer()
                    .map(|d| match s.active {
                        true => d.bg(tk.fb_blue).text_color(tk.white),
                        false => d.text_color(s.color.unwrap_or(tk.text_secondary)).hover(|h| h.bg(tk.hover)),
                    })
                    .child(s.label)
                    .on_click(cx.listener(move |this, _, _, cx| this.edit_quick_filter(cx, |f| flip(f))))
            })
            .collect();
        h_flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .child(div().flex_none().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(caption))
            .child(h_flex().flex_none().h(px(28.)).rounded(px(radius::MD)).border_1().border_color(tk.border).overflow_hidden().children(buttons))
    }

    /// Hạng / Lên cấp / Độ khó / Tướng mở khóa.
    fn render_comp_properties(&self, snapshot: &MetaSnapshot, cx: &mut Context<Self>) -> Div {
        let q = &self.quick;
        let tiers = [CompTier::S, CompTier::A, CompTier::B, CompTier::C]
            .map(|t| Segment { color: Some(tier_color(t)), ..Segment::new(format!("qf-tier-{}", t.letter()), t.letter(), q.tiers.contains(&t), move |f| flip_value(&mut f.tiers, t)) })
            .into();
        let plans = levelling_plans(snapshot)
            .into_iter()
            .map(|p| Segment::new(format!("qf-plan-{p}"), levelling_label(&p), q.levelling.contains(&p), move |f| flip_value(&mut f.levelling, p.clone())))
            .collect();
        let difficulty = [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard]
            .map(|d| Segment::new(format!("qf-diff-{d:?}"), d.label(), q.difficulty.contains(&d), move |f| flip_value(&mut f.difficulty, d)))
            .into();
        // The two unlock choices exclude each other; clicking the active one turns it off.
        let unlock = [(UnlockFilter::NoLocked, "Không cần"), (UnlockFilter::HasLocked, "Có")]
            .map(|(u, label)| Segment::new(format!("qf-unlock-{u:?}"), label, q.unlock == u, move |f| f.unlock = if f.unlock == u { UnlockFilter::Any } else { u }))
            .into();
        h_flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(20.))
            .gap_y(px(8.))
            .child(self.segment_group("Hạng", tiers, cx))
            .child(self.segment_group("Lên cấp", plans, cx))
            .child(self.segment_group("Độ khó", difficulty, cx))
            .child(self.segment_group("Tướng mở khóa", unlock, cx))
    }

    /// The expanded "Bộ lọc" panel; the choices scroll past `tiles_max_h`.
    pub(crate) fn render_filter_panel(&self, snapshot: &MetaSnapshot, tiles_max_h: f32, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        v_flex()
            .flex_none()
            .gap(px(10.))
            .p(px(14.))
            .rounded(px(radius::LG))
            .border_1()
            .border_color(tk.border)
            .bg(tk.surface)
            .child(self.render_comp_properties(snapshot, cx))
            .child(self.render_picker_tabs(cx))
            .child(self.render_picker_body(snapshot, tiles_max_h, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::flip_value;

    #[test]
    fn flip_adds_then_removes() {
        let mut list = vec![1];
        flip_value(&mut list, 2);
        assert_eq!(list, [1, 2]);
        flip_value(&mut list, 1);
        assert_eq!(list, [2]);
    }
}
