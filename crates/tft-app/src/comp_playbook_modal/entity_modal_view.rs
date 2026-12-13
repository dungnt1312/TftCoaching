//! Champion / item / trait / augment detail inside the shared modal (opened for every
//! `NavTarget::Unit/Item/Trait/Augment`): the hover card's content at full size on the left, the
//! meta comps that use it on the right (a row opens that comp's game plan, "← Quay lại" returns),
//! plus "Đội hình dùng …" (comps page pre-filtered) and "Xem trên trang …" buttons.

use gpui_kit::component::scroll::ScrollableElement as _;
use super::{CompPlaybookModal, PlaybookEvent};
use crate::app_navigation::NavTarget;
use crate::comp_view_parts::tier_badge;
use crate::design_tokens::{radius, text_size, tokens};
use crate::entity_hover_card::entity_card_body;
use crate::format_helpers::{avg_place, pct};
use crate::game_icons::{IconKind, game_icon};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, button_icon, ui_button};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::comp_quick_filter::CompQuickFilter;
use tft_core::meta_snapshot::{ItemKind, MetaComp, MetaSnapshot};

/// Comps listed on the right.
const MAX_COMPS: usize = 14;
const CARD_COL_W: f32 = 440.;

fn kind_label(kind: IconKind) -> &'static str {
    match kind {
        IconKind::Champion => "Tướng",
        IconKind::Item => "Trang bị",
        IconKind::Trait => "Tộc / Hệ",
        IconKind::Augment => "Lõi",
    }
}

fn entity_name(snapshot: &MetaSnapshot, kind: IconKind, id: &str) -> String {
    match kind {
        IconKind::Champion => snapshot.unit_name(id),
        IconKind::Item => snapshot.item_name(id),
        IconKind::Trait => snapshot.trait_name(id),
        IconKind::Augment => snapshot.augment_name(id),
    }
}

/// Quick filter of the comps page for this entity (`None` for augments: comps don't list them).
fn comps_filter(snapshot: &MetaSnapshot, kind: IconKind, id: &str) -> Option<CompQuickFilter> {
    let mut f = CompQuickFilter::default();
    match kind {
        IconKind::Champion => f.units.push(id.to_string()),
        IconKind::Trait => f.traits.push(id.to_string()),
        IconKind::Item if snapshot.items.get(id).is_some_and(|i| i.kind == ItemKind::Component) => f.components.push(id.to_string()),
        IconKind::Item => f.items.push(id.to_string()),
        IconKind::Augment => return None,
    }
    Some(f)
}

/// Meta comps that use the entity, best average placement first.
fn comps_using<'a>(snapshot: &'a MetaSnapshot, kind: IconKind, id: &str) -> Vec<&'a MetaComp> {
    let Some(filter) = comps_filter(snapshot, kind, id) else { return Vec::new() };
    let mut comps: Vec<&MetaComp> = snapshot.comps.iter().filter(|c| filter.matches(snapshot, c)).collect();
    comps.sort_by(|a, b| a.stats.avg_place.total_cmp(&b.stats.avg_place));
    comps.truncate(MAX_COMPS);
    comps
}

impl CompPlaybookModal {
    /// "← Quay lại" when there is a previous view.
    pub(super) fn back_button(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        self.can_go_back().then(|| {
            ui_button("pb-back", ButtonVariant::Ghost, ButtonSize::Md, false, false, cx)
                .child(crate::ui::ui_button::button_icon("arrow-left", 15.)).child("Quay lại")
                .tooltip(|window, cx| Tooltip::new("Về mục trước (Alt+←)").build(window, cx))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.go_back(window, cx);
                }))
        })
    }

    pub(super) fn render_entity(&self, snapshot: &MetaSnapshot, kind: IconKind, id: &str, panel_w: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        let name = entity_name(snapshot, kind, id);
        let filter = comps_filter(snapshot, kind, id);
        let page_target = NavTarget::OnPage(Box::new(match kind {
            IconKind::Champion => NavTarget::Unit(id.to_string()),
            IconKind::Item => NavTarget::Item(id.to_string()),
            IconKind::Trait => NavTarget::Trait(id.to_string()),
            IconKind::Augment => NavTarget::Augment(id.to_string()),
        }));
        let mut buttons = h_flex().flex_none().items_center().gap(px(8.)).children(self.back_button(cx));
        if let Some(filter) = filter {
            buttons = buttons.child(
                ui_button("pb-entity-comps", ButtonVariant::Primary, ButtonSize::Md, false, false, cx)
                    .child(crate::ui::ui_button::button_icon("layers", 15.)).child("Lọc đội hình theo mục này")
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(PlaybookEvent::OpenOnPage(NavTarget::CompsFiltered(filter.clone()))))),
            );
        }
        buttons = buttons
            .child(
                ui_button("pb-entity-page", ButtonVariant::Secondary, ButtonSize::Md, false, false, cx)
                    .child(crate::ui::ui_button::button_icon("external-link", 15.)).child(format!("Xem trên trang {}", kind_label(kind)))
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(PlaybookEvent::OpenOnPage(page_target.clone())))),
            )
            .child(
                ui_button("pb-close", ButtonVariant::Ghost, ButtonSize::Md, true, false, cx)
                    .child(button_icon("close", 16.))
                    .tooltip(|window, cx| Tooltip::new("Đóng (Esc)").build(window, cx))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(PlaybookEvent::Close))),
            );
        let header = h_flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .px(px(20.))
            .py(px(14.))
            .border_b_1()
            .border_color(tk.divider)
            .child(game_icon(snapshot, kind, id, 44., cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_size(px(text_size::title())).font_weight(FontWeight::BOLD).child(name.clone()))
                    .child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(kind_label(kind))),
            )
            .child(buttons);
        // Champions, items and traits render their detail view (traits with the comps that use them
        // below it); augments keep their hover-card body + the comps.
        let detail: Option<AnyView> = match kind {
            IconKind::Champion => self.unit_views.get(id).map(|v| v.clone().into()),
            IconKind::Item => self.item_views.get(id).map(|v| v.clone().into()),
            IconKind::Trait => self.trait_views.get(id).map(|v| v.clone().into()),
            IconKind::Augment => None,
        };
        let content = match detail {
            Some(view) => v_flex()
                .p(px(20.))
                .gap(px(16.))
                .child(view)
                .when(kind == IconKind::Trait, |d| d.child(self.comps_column(snapshot, kind, id, &name, cx))),
            None => self.render_entity_card_and_comps(snapshot, kind, id, &name, panel_w, cx),
        };
        // Fixed-height scroll container around the content (a wrapping flex row that scrolls
        // itself grows to its content and pushes the header out of the panel).
        let body = div().flex_1().min_h_0().overflow_y_scrollbar().id(SharedString::from(format!("pb-entity-body-{id}"))).child(content);
        v_flex()
            .id("playbook-panel")
            .track_focus(&self.focus)
            .w(px(panel_w))
            .h(relative(0.92))
            .overflow_hidden()
            .rounded(px(radius::LG))
            .border_1()
            .border_color(tk.border_strong)
            .bg(tk.surface_raised)
            .text_color(tk.text)
            .shadow_lg()
            // A press inside the panel must not count as a scrim click when released outside.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(header)
            .child(body)
    }

    /// Hover-card body on the left, meta comps that use the entity on the right.
    fn render_entity_card_and_comps(&self, snapshot: &MetaSnapshot, kind: IconKind, id: &str, name: &str, panel_w: f32, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let card = v_flex()
            .w(px(CARD_COL_W.min(panel_w - 80.)))
            .flex_none()
            .gap(px(8.))
            .p(px(14.))
            .rounded(px(radius::LG))
            .border_1()
            .border_color(tk.border)
            .bg(tk.surface)
            .text_size(px(text_size::caption()))
            .children(entity_card_body(snapshot, kind, id, cx));
        let comps_col = self.comps_column(snapshot, kind, id, name, cx).flex_1().min_w(px(300.));
        h_flex().flex_wrap().items_start().gap(px(16.)).p(px(20.)).child(card).child(comps_col)
    }

    /// "Đội hình dùng …": the meta comps that use the entity, a row opens that comp.
    fn comps_column(&self, snapshot: &MetaSnapshot, kind: IconKind, id: &str, name: &str, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let comps = comps_using(snapshot, kind, id);
        let comp_rows = comps.iter().map(|comp| {
            let comp_id = comp.id.clone();
            h_flex()
                .id(SharedString::from(format!("pb-entity-comp-{}", comp.id)))
                .items_center()
                .gap(px(10.))
                .p(px(8.))
                .rounded(px(radius::MD))
                .border_1()
                .border_color(tk.border)
                .cursor_pointer()
                .hover(|s| s.bg(tk.hover))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open(&comp_id, window, cx);
                }))
                .child(tier_badge(comp.tier, 22.))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap(px(4.))
                        .child(div().text_size(px(text_size::caption())).font_weight(FontWeight::SEMIBOLD).child(comp.title.clone()))
                        .child(h_flex().flex_wrap().gap(px(3.)).children(comp.units.iter().map(|u| game_icon(snapshot, IconKind::Champion, u, 24., cx)))),
                )
                .child(
                    v_flex()
                        .flex_none()
                        .items_end()
                        .text_size(px(text_size::micro()))
                        .text_color(tk.text_secondary)
                        .child(div().text_size(px(text_size::caption())).font_weight(FontWeight::SEMIBOLD).text_color(tk.text).child(avg_place(comp.stats.avg_place)))
                        .child(format!("Top 4 {}", pct(comp.stats.top4))),
                )
        });
        v_flex()
            .gap(px(8.))
            .child(div().text_size(px(text_size::headline())).font_weight(FontWeight::SEMIBOLD).child(format!("Đội hình dùng {name} ({})", comps.len())))
            .child(div().text_size(px(text_size::micro())).text_color(tk.text_secondary).child("Bấm để xem cách triển khai · xếp theo hạng TB"))
            .children(comp_rows)
            .when(comps.is_empty(), |d| d.child(div().text_color(tk.text_secondary).child("Chưa có đội hình meta nào dùng mục này.")))
    }
}
