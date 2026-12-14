//! One champion of a comp's board, the same everywhere a board is listed (comps page rows, the board
//! lists of the comp detail, the pinned overlay): ★★★ of a 3★ target, portrait with its hover card,
//! carry items over the portrait's bottom edge, name. Only the sizes differ.

use crate::comp_view_parts::hover_card;
use crate::design_tokens::tokens;
use crate::game_icons::{IconKind, game_icon, game_icon_card};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::meta_snapshot::{MetaComp, MetaSnapshot};

#[derive(Clone, Copy)]
pub struct UnitCellSize {
    pub portrait: f32,
    /// Side of a carry item; three of them should fit `width`.
    pub item: f32,
    /// Cell width: the portrait plus side room for the name.
    pub width: f32,
}

/// `scope` keeps element ids unique per place. `extras` = stars + carry items of the final board;
/// without them (early boards) no empty room is kept. Champions outside the final board are dimmed.
pub fn comp_unit_cell(snapshot: &MetaSnapshot, comp: &MetaComp, unit: &str, scope: &str, size: UnitCellSize, extras: bool, cx: &App) -> Div {
    let in_comp = comp.units.iter().any(|u| u == unit);
    let portrait = game_icon(snapshot, IconKind::Champion, unit, size.portrait, cx).when(!in_comp, |d| d.opacity(0.5));
    let name = div()
        .w_full()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .text_center()
        .text_size(px(10.))
        .line_height(px(12.))
        .text_color(tokens(cx).text)
        .child(snapshot.unit_name(unit));
    let cell = v_flex().flex_none().w(px(size.width)).items_center();
    let portrait = hover_card(format!("{scope}-{unit}"), IconKind::Champion, unit, portrait);
    if !extras {
        return cell.child(portrait).child(name.mt(px(4.)));
    }
    let stars = if comp.three_star.iter().any(|u| u == unit) { "★★★" } else { "" };
    let items = comp.carries.iter().find(|c| c.unit == unit).map(|c| c.items.as_slice()).unwrap_or_default();
    cell.child(div().h(px(10.)).text_size(px(9.)).line_height(px(10.)).text_color(rgb(0xf5c542)).child(stars))
        .child(portrait)
        .child(
            h_flex()
                .h(px(size.item))
                .mt(px(-(size.item / 2.)))
                .gap(px(1.))
                .children(items.iter().take(3).enumerate().map(|(k, item)| game_icon_card(snapshot, IconKind::Item, item, size.item, &format!("{scope}-{unit}-{k}"), cx))),
        )
        .child(name)
}
