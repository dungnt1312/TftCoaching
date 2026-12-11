//! Small building blocks shared by the comp detail ("Triển khai" tab extras) and the modal's
//! entity view: muted lines, wrapping rows, item icon + name, placement squares. All return
//! concrete `Div`s and only need `&App`.

use crate::design_tokens::{text_size, tokens};
use crate::game_icons::{IconKind, game_icon_card};
use gpui_kit::component::h_flex;
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;

pub(crate) fn muted(text: impl Into<SharedString>, cx: &App) -> Div {
    div().text_size(px(text_size::caption())).text_color(tokens(cx).text_secondary).child(text.into())
}

/// Wrapping row of icons.
pub(crate) fn wrap(gap: f32) -> Div {
    h_flex().flex_wrap().items_center().gap(px(gap))
}

/// Item icon with its hover card + name next to it.
pub(crate) fn item_with_name(snapshot: &MetaSnapshot, item: &str, size: f32, scope: &str, cx: &App) -> Div {
    h_flex()
        .flex_none()
        .items_center()
        .gap(px(5.))
        .child(game_icon_card(snapshot, IconKind::Item, item, size, scope, cx))
        .child(div().text_size(px(text_size::caption())).child(snapshot.item_name(item)))
}

/// Placement colour: 1st gold, 2nd–4th green, 5th–8th grey (same scale as the player page).
pub(crate) fn placement_color(placement: u8) -> Hsla {
    rgb(match placement {
        1 => 0xe0a422,
        2..=4 => 0x2fa866,
        _ => 0x7d8790,
    })
    .into()
}

/// Square with the placement number.
pub(crate) fn placement_square(placement: u8) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(24.))
        .rounded(px(4.))
        .bg(placement_color(placement))
        .text_color(rgb(0xffffff))
        .text_size(px(text_size::caption()))
        .font_weight(FontWeight::BOLD)
        .child(placement.to_string())
}
