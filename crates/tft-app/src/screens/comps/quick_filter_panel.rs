//! Quick-filter UI of the "Đội hình" hub, collapsed behind the toolbar's "Bộ lọc" button.
//! The panel is a two-column form: a fixed label column, then the controls.
//! - "Lối chơi": play style, difficulty and unlock as three segmented controls on one line.
//! - "Mảnh đồ": the nine basic components as icon toggles.
//! - "Tướng" / "Trang bị" / "Lõi": icon pickers (`quick_filter_picker.rs`), filtered by one search box
//!   in the panel header.
//! Active criteria always show as removable chips in one slim row (`render_active_filters`).

use super::filter_chip_widgets::chip;
use super::quick_filter_picker::PickerKind;
use super::quick_filter_state::{active_count, toggle};
use crate::design_tokens::{radius, text_size, tokens};
use crate::game_icons::{IconKind, game_icon};
use crate::screens::comps_screen::CompsScreen;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::comp_quick_filter::{CompQuickFilter, PlayStyle, UnlockFilter};
use tft_core::meta_snapshot::{Difficulty, ItemKind, MetaSnapshot};

/// Width of the panel's label column.
const LABEL_W: f32 = 112.;

/// One option of a segmented control.
struct Segment {
    id: String,
    label: &'static str,
    active: bool,
    set: Box<dyn Fn(&mut CompQuickFilter)>,
}

impl CompsScreen {
    /// Joined buttons in one outlined pill; the active one is filled with accent text.
    fn segmented(&self, segments: Vec<Segment>, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let last = segments.len().saturating_sub(1);
        h_flex()
            .flex_none()
            .h(px(26.))
            .rounded(px(radius::MD))
            .border_1()
            .border_color(tk.border)
            .overflow_hidden()
            .children(segments.into_iter().enumerate().map(|(i, s)| {
                let set = std::rc::Rc::new(s.set);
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
                    .when(s.active, |d| d.bg(tk.selected).text_color(tk.accent_text))
                    .when(!s.active, |d| d.text_color(tk.text_secondary).hover(|h| h.bg(tk.hover).text_color(tk.text)))
                    .child(s.label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let set = set.clone();
                        this.edit_quick_filter(cx, move |f| set(f))
                    }))
            }))
    }

    /// One form row: muted label (with the pick count) on the left, controls on the right.
    fn form_row(label: String, content: impl IntoElement, cx: &App) -> Div {
        let tk = tokens(cx);
        h_flex()
            .items_start()
            .gap(px(12.))
            .child(div().flex_none().w(px(LABEL_W)).pt(px(6.)).text_size(px(text_size::caption())).font_weight(FontWeight::MEDIUM).text_color(tk.text_secondary).child(label))
            .child(div().flex_1().min_w_0().child(content))
    }

    /// Form row of an icon picker: label with its own search box under it, tiles on the right.
    fn picker_form_row(label: String, search: Div, tiles: AnyElement, cx: &App) -> Div {
        let tk = tokens(cx);
        h_flex()
            .items_start()
            .gap(px(12.))
            .child(
                v_flex()
                    .flex_none()
                    .w(px(LABEL_W))
                    .gap(px(4.))
                    .child(div().pt(px(2.)).text_size(px(text_size::caption())).font_weight(FontWeight::MEDIUM).text_color(tk.text_secondary).child(label))
                    .child(search),
            )
            .child(div().flex_1().min_w_0().child(tiles))
    }

    /// A small caption in front of a segmented control on the "Lối chơi" line.
    fn inline_label(text: &'static str, cx: &App) -> Div {
        div().flex_none().text_size(px(text_size::caption())).text_color(tokens(cx).text_tertiary).child(text)
    }

    /// The expanded "Bộ lọc" panel.
    pub(crate) fn render_filter_panel(&self, snapshot: &MetaSnapshot, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let q = self.quick.clone();
        let seg = |id: &str, label: &'static str, active: bool, set: Box<dyn Fn(&mut CompQuickFilter)>| Segment { id: id.to_string(), label, active, set };
        let style = self.segmented(
            vec![
                seg("qf-style-all", "Tất cả", q.style.is_none(), Box::new(|f| f.style = None)),
                seg("qf-style-reroll", PlayStyle::Reroll.label(), q.style == Some(PlayStyle::Reroll), Box::new(|f| f.style = Some(PlayStyle::Reroll))),
                seg("qf-style-fast", PlayStyle::Fast.label(), q.style == Some(PlayStyle::Fast), Box::new(|f| f.style = Some(PlayStyle::Fast))),
            ],
            cx,
        );
        let mut diff = vec![seg("qf-diff-all", "Tất cả", q.difficulty.is_none(), Box::new(|f| f.difficulty = None))];
        for d in [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard] {
            diff.push(seg(&format!("qf-diff-{d:?}"), d.label(), q.difficulty == Some(d), Box::new(move |f| f.difficulty = Some(d))));
        }
        let diff = self.segmented(diff, cx);
        let unlock = self.segmented(
            [(UnlockFilter::Any, "Tất cả"), (UnlockFilter::NoLocked, "Không cần"), (UnlockFilter::HasLocked, "Có tướng mở khóa")]
                .into_iter()
                .map(|(u, label)| seg(&format!("qf-unlock-{u:?}"), label, q.unlock == u, Box::new(move |f| f.unlock = u)))
                .collect(),
            cx,
        );
        let play = h_flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(8.))
            .gap_y(px(6.))
            .child(Self::inline_label("Kiểu", cx))
            .child(style)
            .child(div().w(px(8.)))
            .child(Self::inline_label("Độ khó", cx))
            .child(diff)
            .child(div().w(px(8.)))
            .child(Self::inline_label("Mở khóa", cx))
            .child(unlock);

        // Basic components: icon toggles, a comp must use every selected one.
        let crafted_from: std::collections::HashSet<&str> =
            snapshot.items.values().filter(|i| i.kind == ItemKind::Completed && i.recipe.len() == 2).flat_map(|i| i.recipe.iter().map(String::as_str)).collect();
        let components: Vec<Stateful<Div>> = snapshot
            .items_of_kind(ItemKind::Component)
            .into_iter()
            .filter(|id| crafted_from.contains(id))
            .map(|id| {
                let active = q.components.iter().any(|c| c == id);
                let target = id.to_string();
                let name = SharedString::from(snapshot.item_name(id));
                div()
                    .id(SharedString::from(format!("qf-comp-{id}")))
                    .flex_none()
                    .p(px(2.))
                    .rounded(px(radius::MD))
                    .border_2()
                    .border_color(if active { tk.accent_text } else { transparent_black() })
                    .when(active, |d| d.bg(tk.selected))
                    .cursor_pointer()
                    .hover(|s| s.bg(tk.hover))
                    .child(game_icon(snapshot, IconKind::Item, id, 24., cx))
                    .tooltip(move |window, cx| Tooltip::new(name.clone()).build(window, cx))
                    .on_click(cx.listener(move |this, _, _, cx| this.edit_quick_filter(cx, |f| toggle(&mut f.components, &target))))
            })
            .collect();

        let count_label = |kind: PickerKind| {
            let n = kind.picked(&q).len();
            if n > 0 { format!("{} ({n})", kind.label()) } else { kind.label().to_string() }
        };
        let header = h_flex()
            .items_center()
            .gap(px(10.))
            .child(div().text_size(px(text_size::headline())).font_weight(FontWeight::SEMIBOLD).child("Bộ lọc đội hình"))
            .child(div().flex_1().min_w_0().truncate().text_size(px(text_size::caption())).text_color(tk.text_secondary).child("Chọn nhiều mục: đội phải có đủ mọi mục đã chọn"));
        let mut form = v_flex()
            .gap(px(10.))
            .child(Self::form_row("Lối chơi".into(), play, cx))
            .child(Self::form_row("Mảnh đồ".into(), h_flex().flex_wrap().gap(px(2.)).children(components), cx));
        for kind in [PickerKind::Units, PickerKind::Items, PickerKind::Augments] {
            let search = self.render_pick_search(kind, cx);
            let row = self.render_pick_row(snapshot, kind, cx);
            form = form.child(Self::picker_form_row(count_label(kind), search, row, cx));
        }
        v_flex()
            .gap(px(12.))
            .p(px(14.))
            .rounded(px(radius::LG))
            .border_1()
            .border_color(tk.border)
            .bg(tk.surface)
            .child(header)
            .child(div().h(px(1.)).bg(tk.border))
            .child(form)
    }

    /// Slim row of removable chips for every active criterion + "Xóa lọc"; `None` when no filter.
    pub(crate) fn render_active_filters(&self, snapshot: &MetaSnapshot, cx: &mut Context<Self>) -> Option<Div> {
        let q = &self.quick;
        if active_count(q) == 0 {
            return None;
        }
        let tk = tokens(cx);
        let mut chips: Vec<Stateful<Div>> = Vec::new();
        let mut text_chip = |id: &str, label: String, cx: &mut Context<Self>, clear: fn(&mut CompQuickFilter)| {
            chips.push(chip(SharedString::from(format!("qf-active-{id}")), label, true, cx).child(crate::ui::ui_button::button_icon("close", 11.)).on_click(cx.listener(move |this, _, _, cx| this.edit_quick_filter(cx, |f| clear(f)))));
        };
        if let Some(style) = q.style {
            text_chip("style", style.label().to_string(), cx, |f| f.style = None);
        }
        if let Some(d) = q.difficulty {
            text_chip("diff", format!("Độ khó: {}", d.label()), cx, |f| f.difficulty = None);
        }
        match q.unlock {
            UnlockFilter::NoLocked => text_chip("unlock", "Không cần mở khóa".into(), cx, |f| f.unlock = UnlockFilter::Any),
            UnlockFilter::HasLocked => text_chip("unlock", "Có tướng mở khóa".into(), cx, |f| f.unlock = UnlockFilter::Any),
            UnlockFilter::Any => {}
        }
        let mut row = h_flex().flex_wrap().items_center().gap(px(6.)).child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child("Đang lọc:")).children(chips);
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
