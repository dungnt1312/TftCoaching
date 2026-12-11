//! Detail modal of the "Lõi" page: the selected augment's tinted icon, name, rarity, MetaTFT tier,
//! description, and the traits / champions it names with the meta comps playing them
//! (`augment_related_comps`). No augment win rates or placements (Riot policy).

use crate::app_navigation::{NavTarget, navigate};
use crate::comp_view_parts::tier_badge;
use crate::design_tokens::{radius, text_size, tokens};
use crate::game_icons::{IconKind, game_icon};
use tft_core::augment_related_comps::augment_links;
use crate::screens::augments_screen::{AugmentsScreen, RARITIES};
use crate::ui::ui_button::{ButtonSize, IconButtonVariant, ui_icon_button};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;

/// Widest the modal panel gets.
const PANEL_MAX_W: f32 = 520.;

/// Small coloured pill ("Vàng", "Bậc S").
fn pill(text: String, bg: Hsla) -> Div {
    div().px(px(8.)).py(px(2.)).rounded_full().bg(bg).text_color(rgb(0x1a1a1a)).text_size(px(text_size::micro())).font_weight(FontWeight::BOLD).child(text)
}

impl AugmentsScreen {
    /// Traits / champions the augment's text names and the meta comps playing them (no augment
    /// stats involved). Generic augments get a one-line note instead.
    fn render_related(&self, s: &MetaSnapshot, id: &str, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let links = augment_links(s, id);
        let title = div().text_size(px(text_size::caption())).font_weight(FontWeight::SEMIBOLD).text_color(tk.text_secondary);
        if links.traits.is_empty() && links.units.is_empty() {
            return v_flex().gap(px(4.)).child(title.child("Hợp đội hình nào")).child(
                div().text_size(px(text_size::caption())).text_color(tk.text_tertiary).child("Lõi chung (không gắn tộc/hệ hay tướng cụ thể): chọn theo kinh tế, máu và đội đang chơi."),
            );
        }
        let chips = links
            .traits
            .iter()
            .map(|t| h_flex().gap(px(4.)).items_center().child(game_icon(s, IconKind::Trait, t, 16., cx)).child(s.trait_name(t)))
            .chain(links.units.iter().map(|u| h_flex().gap(px(4.)).items_center().child(game_icon(s, IconKind::Champion, u, 18., cx)).child(s.unit_name(u))))
            .map(|c| c.px(px(6.)).py(px(2.)).rounded(px(radius::MD)).bg(tk.fill_secondary).text_size(px(text_size::caption())));
        let comps = links.comps.iter().filter_map(|i| s.comps.get(*i)).map(|comp| {
            let comp_id = comp.id.clone();
            h_flex()
                .id(SharedString::from(format!("aug-related-{}", comp.id)))
                .gap(px(6.))
                .items_center()
                .px(px(6.))
                .py(px(4.))
                .rounded(px(radius::MD))
                .cursor_pointer()
                .hover(|d| d.bg(tk.hover))
                .on_click(move |_, _, cx| navigate(NavTarget::Comp(comp_id.clone()), cx))
                .child(tier_badge(comp.tier, 16.))
                .child(div().flex_1().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap().text_size(px(text_size::caption())).child(comp.title.clone()))
        });
        v_flex()
            .gap(px(6.))
            .child(title.child("Nhắc tới"))
            .child(h_flex().flex_wrap().gap(px(4.)).children(chips))
            .when(!links.comps.is_empty(), |d| d.child(div().text_size(px(text_size::caption())).font_weight(FontWeight::SEMIBOLD).text_color(tk.text_secondary).child("Đội hình meta đang chơi tộc/tướng này")))
            .children(comps)
    }

    /// Closes the modal and hands the keyboard back to the search box (page shortcuts keep working).
    pub(crate) fn close_detail(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.take().is_some() {
            let handle = self.search.read(cx).focus_handle(cx);
            window.focus(&handle, cx);
            cx.notify();
        }
    }

    /// Modal of the selected augment over the page (scrim, centered panel; ✕ / Esc / click
    /// outside closes), `None` when nothing is selected.
    pub(crate) fn render_detail_modal(&self, s: &MetaSnapshot, cx: &mut Context<Self>) -> Option<AnyElement> {
        let id = self.selected.clone().filter(|id| s.augments.contains_key(id))?;
        let tk = tokens(cx);
        let info = &s.augments[&id];
        let tier = s.augment_tiers.iter().find(|t| t.augments.iter().any(|a| a == &id));
        let rarity = RARITIES.iter().find(|(r, _)| *r == info.rarity);
        let close = ui_icon_button("aug-modal-close", "close", IconButtonVariant::Ghost, ButtonSize::Md, false, false, cx)
            .tooltip(|window, cx| Tooltip::new("Đóng (Esc)").build(window, cx))
            .on_click(cx.listener(|this, _, window, cx| this.close_detail(window, cx)));
        let header = h_flex()
            .flex_none()
            .gap(px(12.))
            .items_center()
            .px(px(16.))
            .py(px(14.))
            .child(self.augment_icon(s, &id, 64., cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(6.))
                    .child(div().font_weight(FontWeight::BOLD).text_size(px(text_size::headline())).child(info.name.clone()))
                    .child(
                        h_flex()
                            .gap(px(6.))
                            .when_some(rarity, |d, (r, label)| d.child(pill(label.to_string(), super::augment_tier_grid::rarity_color(r))))
                            .when_some(tier, |d, t| d.child(pill(format!("Bậc {}", t.label), super::augment_tier_grid::parse_hex(&t.color)))),
                    ),
            )
            .child(close);
        let body = v_flex()
            .id("aug-modal-body")
            .flex_shrink_1()
            .min_h_0()
            .overflow_y_scrollbar()
            .gap(px(12.))
            .px(px(16.))
            .pt(px(12.))
            .pb(px(16.))
            .border_t_1()
            .border_color(tk.divider)
            .child(div().text_size(px(text_size::body())).line_height(px(20.)).text_color(tk.text).child(info.desc.clone()))
            .child(self.render_related(s, &id, cx))
            .child(div().text_size(px(text_size::micro())).text_color(tk.text_tertiary).child("Bậc theo bảng xếp hạng của MetaTFT · chỉ để tra cứu ngoài trận."));
        let panel = v_flex()
            .id("aug-modal-panel")
            .w(relative(0.94))
            .max_w(px(PANEL_MAX_W))
            .max_h(relative(0.85))
            .overflow_hidden()
            .rounded(px(radius::LG))
            .border_1()
            .border_color(tk.border_strong)
            .bg(tk.surface_raised)
            .shadow_lg()
            // Presses inside the panel must not reach the scrim (which closes the modal).
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(header)
            .child(body);
        Some(
            div()
                .id("aug-modal-scrim")
                .track_focus(&self.modal_focus)
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(tk.scrim)
                // Blocks hover / wheel to the rows below so the modal body takes the wheel.
                .occlude()
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| this.close_detail(window, cx)))
                .child(panel)
                .into_any_element(),
        )
    }
}
