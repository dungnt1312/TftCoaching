//! Bottom of the team builder: "Tướng" / "Trang bị" tabs with one search box. Champions (by cost)
//! and items (by kind) can be clicked (champion → first empty hex, item → selected unit) or
//! dragged onto a hex. Dropping a board champion back here removes it from the board.

use super::builder_drag_payloads::{DragItem, DragPreview, DragUnit};
use crate::comp_view_parts::{cost_color, search_box};
use crate::design_tokens::{radius, text_size, tokens};
use crate::entity_hover_card::with_card;
use crate::game_icons::{IconKind, game_icon};
use crate::screens::builder_screen::{BuilderScreen, PoolTab};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, ui_button};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::*;
use tft_core::meta_snapshot::{ItemKind, MetaSnapshot};
use tft_core::text_search::SearchKey;

const UNIT_PX: f32 = 40.;
const TILE_W: f32 = 50.;
const ITEM_PX: f32 = 32.;
/// Item groups shown, in order (other kinds are internal / not buildable).
const ITEM_GROUPS: [(ItemKind, &str); 5] = [
    (ItemKind::Component, "Thành phần"),
    (ItemKind::Completed, "Hoàn chỉnh"),
    (ItemKind::Emblem, "Ấn"),
    (ItemKind::Artifact, "Tạo tác"),
    (ItemKind::Radiant, "Ánh sáng"),
];

impl BuilderScreen {
    fn unit_tile(&self, s: &MetaSnapshot, id: &str, hex_w: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        let unit = id.to_string();
        let on_board = self.board().units().iter().any(|u| u == id);
        let tile = v_flex()
            .id(SharedString::from(format!("planner-unit-{id}")))
            .w(px(TILE_W))
            .items_center()
            .gap(px(1.))
            .cursor_grab()
            .when(on_board, |d| d.opacity(0.45))
            .child(game_icon(s, IconKind::Champion, id, UNIT_PX, cx))
            .child(div().w_full().text_center().overflow_hidden().text_ellipsis().whitespace_nowrap().text_size(px(text_size::micro())).text_color(tk.text).child(s.unit_name(id)))
            .on_drag(DragUnit { unit: unit.clone(), from: None }, move |d, grab, _, cx| DragPreview::unit(d, hex_w, grab, cx))
            .on_click(cx.listener(move |this, _, _, cx| this.add_unit(&unit, cx)));
        with_card(tile, IconKind::Champion, id)
    }

    fn item_tile(&self, s: &MetaSnapshot, id: &str, cx: &mut Context<Self>) -> Stateful<Div> {
        let item = id.to_string();
        let tile = div()
            .id(SharedString::from(format!("planner-item-{id}")))
            .cursor_grab()
            .child(game_icon(s, IconKind::Item, id, ITEM_PX, cx))
            .on_drag(DragItem { item: item.clone() }, |d, grab, _, cx| DragPreview::item(d, grab, cx))
            .on_click(cx.listener(move |this, _, _, cx| this.add_item(&item, cx)));
        with_card(tile, IconKind::Item, id)
    }

    fn units_grid(&self, s: &MetaSnapshot, hex_w: f32, cx: &mut Context<Self>) -> Div {
        let mut costs: Vec<u8> = s.champion_pool().iter().map(|(_, u)| u.cost).collect();
        costs.dedup();
        let pool = s.champion_pool();
        let groups = costs.into_iter().filter_map(|cost| {
            let tiles: Vec<Stateful<Div>> = pool
                .iter()
                .filter(|(_, u)| u.cost == cost)
                .filter(|(_, u)| {
                    let names: Vec<String> = u.traits.iter().map(|t| s.trait_name(t)).collect();
                    SearchKey::new(std::iter::once(u.name.as_str()).chain(names.iter().map(String::as_str))).matches(&self.query)
                })
                .map(|(id, _)| self.unit_tile(s, id, hex_w, cx))
                .collect();
            (!tiles.is_empty()).then(|| {
                h_flex()
                    .items_start()
                    .gap(px(8.))
                    .child(div().w(px(34.)).pt(px(12.)).text_size(px(text_size::caption())).font_weight(FontWeight::BOLD).text_color(cost_color(cost)).child(format!("{cost}$")))
                    .child(h_flex().flex_1().flex_wrap().gap(px(6.)).children(tiles))
            })
        });
        v_flex().gap(px(8.)).children(groups)
    }

    fn items_grid(&self, s: &MetaSnapshot, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let groups = ITEM_GROUPS.iter().filter_map(|(kind, label)| {
            let tiles: Vec<Stateful<Div>> =
                s.items_of_kind(*kind).into_iter().filter(|id| SearchKey::new([s.item_name(id).as_str()]).matches(&self.query)).map(|id| self.item_tile(s, id, cx)).collect();
            (!tiles.is_empty()).then(|| {
                v_flex()
                    .gap(px(4.))
                    .child(div().text_size(px(text_size::caption())).font_weight(FontWeight::SEMIBOLD).text_color(tk.text_secondary).child(*label))
                    .child(h_flex().flex_wrap().gap(px(4.)).children(tiles))
            })
        });
        v_flex().gap(px(10.)).children(groups)
    }

    pub(crate) fn render_pool(&self, s: &MetaSnapshot, hex_w: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        let tab = |id: &'static str, label: &'static str, value: PoolTab, cx: &mut Context<Self>| {
            let variant = if self.tab == value { ButtonVariant::Selected } else { ButtonVariant::Secondary };
            ui_button(id, variant, ButtonSize::Sm, false, false, cx).child(label).on_click(cx.listener(move |this, _, _, cx| {
                this.tab = value;
                cx.notify();
            }))
        };
        let hint = match self.tab {
            PoolTab::Units => "Bấm hoặc kéo tướng lên bàn · kéo tướng trên bàn thả vào đây để bỏ",
            PoolTab::Items => "Kéo trang bị thả lên tướng, hoặc chọn tướng trên bàn rồi bấm trang bị",
        };
        v_flex()
            .id("planner-pool")
            .flex_1()
            .min_h(px(300.))
            .gap(px(8.))
            .p(px(10.))
            .rounded(px(radius::LG))
            .border_1()
            .border_color(tk.border)
            .drag_over::<DragUnit>({
                let hover = tk.hover;
                move |style, _, _, _| style.bg(hover)
            })
            .on_drop(cx.listener(|this, drag: &DragUnit, _, cx| {
                if let Some(cell) = drag.from {
                    this.state.current.remove(cell);
                    this.board_changed(cx);
                }
            }))
            .child(
                h_flex()
                    .gap(px(6.))
                    .items_center()
                    .child(tab("planner-tab-units", "Tướng", PoolTab::Units, cx))
                    .child(tab("planner-tab-items", "Trang bị", PoolTab::Items, cx))
                    .child(div().ml(px(8.)).text_size(px(text_size::micro())).text_color(tk.text_tertiary).child(hint))
                    .child(div().ml_auto().child(search_box(&self.search, Some(260.), cx))),
            )
            .child(div().id("planner-pool-scroll").flex_1().min_h_0().overflow_y_scrollbar().pr(px(crate::ui::ui_layout::SCROLL_GUTTER)).child(match self.tab {
                PoolTab::Units => self.units_grid(s, hex_w, cx),
                PoolTab::Items => self.items_grid(s, cx),
            }))
    }
}
