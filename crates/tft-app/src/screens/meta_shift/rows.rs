//! Row widgets of the "Biến động" page: a comp row (tier badge, title, unit icons, stat lines) and
//! an entity row (champion / item / trait icon, name, average-place delta, play-rate delta).
//! Colour rule: lower average placement is better, so a negative number is green, positive red.

use crate::app_navigation::{NavTarget, navigate};
use crate::comp_view_parts::{tier_badge, trait_unit_count};
use crate::design_tokens::{radius, text_size, tokens};
use crate::format_helpers::avg_place;
use crate::game_icons::{IconKind, game_icon};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::meta_shift_diff::EntityMove;
use tft_core::meta_snapshot::{CompTier, MetaSnapshot};

/// Max unit icons drawn per comp row.
const MAX_ICONS: usize = 9;

/// "+0.30" / "-0.30".
pub fn signed(value: f64) -> String {
    format!("{value:+.2}")
}

/// Green when `value` is below zero (better average placement), red when above.
pub fn signed_color(value: f64, cx: &App) -> Hsla {
    let tk = tokens(cx);
    if value < 0. { tk.success } else { tk.danger }
}

/// Everything one comp row shows; `target` = page opened on click (None = not clickable).
pub struct CompRowData<'a> {
    pub title: &'a str,
    pub units: &'a [String],
    pub tier: CompTier,
    pub target: Option<NavTarget>,
    /// Right-aligned text lines (text, colour), top to bottom.
    pub lines: Vec<(String, Hsla)>,
}

fn clickable_row(id: SharedString, target: Option<NavTarget>, cx: &App) -> Stateful<Div> {
    let tk = tokens(cx);
    h_flex()
        .id(id)
        .flex_none()
        .w_full()
        .items_center()
        .gap(px(8.))
        .p(px(6.))
        .rounded(px(radius::MD))
        .border_1()
        .border_color(tk.border)
        .when_some(target, |d, target| {
            d.cursor_pointer().hover(|s| s.bg(tk.hover)).on_click(move |_, _, cx| navigate(target.clone(), cx))
        })
}

pub fn comp_row(id: SharedString, snapshot: &MetaSnapshot, data: CompRowData, cx: &App) -> Stateful<Div> {
    let tk = tokens(cx);
    let mut units: Vec<&String> = data.units.iter().collect();
    // Priciest first: the carries are what identifies a comp.
    units.sort_by_key(|u| (std::cmp::Reverse(snapshot.unit_cost(u)), snapshot.unit_name(u)));
    let icons = h_flex().gap(px(2.)).children(units.into_iter().take(MAX_ICONS).map(|u| game_icon(snapshot, IconKind::Champion, u, 24., cx)));
    let lines = data.lines.into_iter().map(|(text, color)| div().text_size(px(text_size::caption())).text_color(color).child(text));
    clickable_row(id, data.target, cx)
        .child(tier_badge(data.tier, 26., cx))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(px(3.))
                .child(
                    div()
                        .w_full()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(text_size::body()))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(tk.text)
                        .child(data.title.to_string()),
                )
                .child(icons),
        )
        .child(v_flex().flex_none().items_end().children(lines))
}

/// Champion / item / trait-tier row with the placement and play-rate deltas.
pub fn entity_row(id: SharedString, snapshot: &MetaSnapshot, kind: IconKind, m: &EntityMove, cx: &App) -> Stateful<Div> {
    let tk = tokens(cx);
    let (name, target) = match kind {
        IconKind::Champion => (snapshot.unit_name(&m.id), NavTarget::Unit(m.id.clone())),
        IconKind::Item => (snapshot.item_name(&m.id), NavTarget::Item(m.id.clone())),
        IconKind::Trait => (format!("{} {}", trait_unit_count(snapshot, &m.id, m.tier), snapshot.trait_name(&m.id)), NavTarget::Trait(m.id.clone())),
        IconKind::Augment => (snapshot.augment_name(&m.id), NavTarget::Augment(m.id.clone())),
    };
    clickable_row(id, Some(target), cx)
        .child(game_icon(snapshot, kind, &m.id, 28., cx))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(text_size::body()))
                .text_color(tk.text)
                .child(name),
        )
        .child(
            v_flex()
                .flex_none()
                .items_end()
                .child(
                    div()
                        .text_size(px(text_size::caption()))
                        .text_color(signed_color(m.d_avg_place, cx))
                        .child(format!("TB {} ({})", avg_place(m.avg_place_now), signed(m.d_avg_place))),
                )
                .child(
                    div()
                        .text_size(px(text_size::micro()))
                        .text_color(tk.text_secondary)
                        .child(format!("Tỉ lệ chơi {:+.1}%", m.d_play_rate * 100.)),
                ),
        )
}
