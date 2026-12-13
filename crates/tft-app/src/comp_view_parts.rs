//! Small render helpers shared by the comps list and the live suggestions: cost-coloured unit
//! chips, item chips (with owned / craftable / missing state), stat lines and section cards.

use crate::app_navigation::{NavTarget, navigate};
use crate::design_tokens::{radius, text_size, tokens};
use crate::game_icons::{IconKind, game_icon, game_icon_card};
use gpui_kit::component::input::{Input, InputState};
use crate::entity_hover_card::{entity_of, with_card, with_card_hint};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::item_allocation::ItemOwnership;
use tft_core::meta_snapshot::{CompStats, MetaSnapshot};

/// TFT cost colours (1 grey, 2 green, 3 blue, 4 purple, 5 gold).
pub fn cost_color(cost: u8) -> Hsla {
    rgb(match cost {
        0 | 1 => 0x8a949e,
        2 => 0x1fa34a,
        3 => 0x2f7fe0,
        4 => 0xa344e0,
        _ => 0xe0a422,
    })
    .into()
}

/// Champion portrait (cost-coloured border) with the name underneath, stars above when ≥2★;
/// `dim` for units not owned.
pub fn unit_chip(snapshot: &MetaSnapshot, unit: &str, star: Option<u8>, dim: bool, cx: &App) -> Div {
    let tk = tokens(cx);
    v_flex()
        .flex_none()
        .w(px(48.))
        .items_center()
        .gap(px(2.))
        .when(dim, |d| d.opacity(0.4))
        .when_some(star.filter(|s| *s >= 2), |d, s| {
            d.child(div().h(px(10.)).text_size(px(9.)).line_height(px(10.)).text_color(rgb(0xf5c542)).child("★".repeat(s as usize)))
        })
        .child(game_icon(snapshot, IconKind::Champion, unit, 38., cx))
        .child(
            div()
                .w_full()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_center()
                .text_size(px(10.5))
                .line_height(px(13.))
                .text_color(if dim { tk.text_secondary } else { tk.text })
                .child(snapshot.unit_name(unit)),
        )
}

/// Item icon + name; ownership colours the border and adds a mark (✓ owned, ⚒ craftable).
pub fn item_chip(snapshot: &MetaSnapshot, item: &str, ownership: Option<ItemOwnership>, cx: &App) -> Div {
    let tk = tokens(cx);
    let (mark, color, border) = match ownership {
        Some(ItemOwnership::Owned) => ("✓ ", tk.success, tk.success),
        Some(ItemOwnership::Craftable) => ("⚒ ", tk.accent_text, tk.accent_text),
        Some(ItemOwnership::Missing) => ("", tk.text_secondary, tk.border),
        None => ("", tk.text, tk.border),
    };
    h_flex()
        .flex_none()
        .items_center()
        .gap(px(5.))
        .pl(px(2.))
        .pr(px(7.))
        .py(px(2.))
        .rounded(px(radius::MD))
        .border_1()
        .border_color(border)
        .text_size(px(text_size::caption()))
        .text_color(color)
        .child(game_icon(snapshot, IconKind::Item, item, 22., cx))
        .child(format!("{mark}{}", snapshot.item_name(item)))
}

/// "Top 4 55% · Nhất 15% · Hạng TB 4.21 · 192k trận".
pub fn stats_line(stats: &CompStats) -> String {
    let games = if stats.games >= 1000. { format!("{:.0}k", stats.games / 1000.) } else { format!("{:.0}", stats.games) };
    format!(
        "Top 4 {:.0}% · Nhất {:.0}% · Hạng TB {:.2} · {games} trận",
        stats.top4 * 100.,
        stats.win * 100.,
        stats.avg_place
    )
}

/// Bordered card used for comps and suggestions.
pub fn card(id: impl Into<ElementId>, selected: bool, cx: &App) -> Stateful<Div> {
    let tk = tokens(cx);
    v_flex()
        .id(id)
        // Never shrunk by a scrolling parent column.
        .flex_none()
        .gap(px(8.))
        .p(px(12.))
        .rounded(px(radius::LG))
        .border_1()
        .border_color(if selected { tk.accent_text } else { tk.border })
        .bg(tk.surface)
}

/// Small muted label above a group of chips.
pub fn section_label(text: impl Into<SharedString>, cx: &App) -> Div {
    div().text_size(px(text_size::caption())).font_weight(FontWeight::SEMIBOLD).text_color(tokens(cx).text_secondary).child(text.into())
}

/// Wrapping row of chips.
pub fn chip_row() -> Div {
    h_flex().flex_wrap().gap(px(6.))
}

/// A comp's final board as MetaTFT shows it: champion portraits with each carry's 3 items
/// as mini icons underneath.
#[allow(dead_code)] // public helper for other screens; the comps page uses `comp_board_starred`
pub fn comp_board(snapshot: &MetaSnapshot, comp: &tft_core::meta_snapshot::MetaComp, cx: &App) -> Div {
    let mut units: Vec<&String> = comp.units.iter().collect();
    // Cheapest first, like the in-game board planner.
    units.sort_by_key(|u| (snapshot.unit_cost(u), snapshot.unit_name(u)));
    chip_row().children(units.into_iter().map(|unit| {
        let items = comp.carries.iter().find(|c| &c.unit == unit).map(|c| c.items.clone()).unwrap_or_default();
        v_flex()
            .flex_none()
            .items_center()
            .gap(px(2.))
            .child(unit_chip(snapshot, unit, None, false, cx))
            .child(h_flex().h(px(15.)).gap(px(1.)).children(items.iter().map(|i| game_icon(snapshot, IconKind::Item, i, 15., cx))))
    }))
}

/// Like `comp_board`, but with a ★★★ line above the units the comp plays at 3★ (every cell keeps
/// the line's height so portraits stay aligned across the wrapped rows).
#[allow(dead_code)] // the comps page now draws its own row board (`comps/comp_row_units.rs`)
pub fn comp_board_starred(snapshot: &MetaSnapshot, comp: &tft_core::meta_snapshot::MetaComp, cx: &App) -> Div {
    starred_board(snapshot, comp, None, cx)
}

#[allow(dead_code)]
fn starred_board(snapshot: &MetaSnapshot, comp: &tft_core::meta_snapshot::MetaComp, links: Option<&str>, cx: &App) -> Div {
    let mut units: Vec<&String> = comp.units.iter().collect();
    units.sort_by_key(|u| (snapshot.unit_cost(u), snapshot.unit_name(u)));
    chip_row().children(units.into_iter().map(|unit| {
        let items = comp.carries.iter().find(|c| &c.unit == unit).map(|c| c.items.clone()).unwrap_or_default();
        let stars = if comp.three_star.contains(unit) { "★★★" } else { "" };
        let chip = match links {
            Some(scope) => link(format!("{scope}-board-unit-{unit}"), NavTarget::Unit(unit.clone()), unit_chip(snapshot, unit, None, false, cx)).into_any_element(),
            None => hover_card(format!("brd-unit-{unit}"), IconKind::Champion, unit, unit_chip(snapshot, unit, None, false, cx)).into_any_element(),
        };
        let icons = h_flex().h(px(15.)).gap(px(1.)).children(items.iter().enumerate().map(|(i, item)| {
            let icon = game_icon(snapshot, IconKind::Item, item, 15., cx);
            match links {
                Some(scope) => link_with_tip(
                    format!("{scope}-board-item-{unit}-{i}"),
                    NavTarget::Item(item.clone()),
                    icon,
                    format!("{} · Xem chi tiết", snapshot.item_name(item)),
                )
                .into_any_element(),
                None => game_icon_card(snapshot, IconKind::Item, item, 15., &format!("brd-{unit}-{i}"), cx).into_any_element(),
            }
        }));
        v_flex()
            .flex_none()
            .items_center()
            .gap(px(2.))
            .child(div().h(px(10.)).text_size(px(9.)).line_height(px(10.)).text_color(rgb(0xf5c542)).child(stars))
            .child(chip)
            .child(icons)
    }))
}

/// Colour of a comp tier letter (S red … C green).
pub fn tier_color(tier: tft_core::meta_snapshot::CompTier) -> Hsla {
    use tft_core::meta_snapshot::CompTier;
    crate::design_tokens::grade_color(match tier {
        CompTier::S => 'S',
        CompTier::A => 'A',
        CompTier::B => 'B',
        CompTier::C => 'C',
    })
}

/// Square tier letter badge.
pub fn tier_badge(tier: tft_core::meta_snapshot::CompTier, size: f32) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(size))
        .rounded(px(radius::MD))
        .bg(tier_color(tier))
        .text_color(rgb(0x1a1a1a))
        .text_size(px(size * 0.55))
        .font_weight(FontWeight::BOLD)
        .child(tier.letter())
}

/// Units of a trait tier (`tier` is 1-based into the breakpoints): "2", "4", "6"…
pub fn trait_unit_count(snapshot: &MetaSnapshot, trait_id: &str, tier: u8) -> u32 {
    snapshot.traits.get(trait_id).and_then(|t| t.breakpoints.get(tier.saturating_sub(1) as usize)).copied().unwrap_or(tier as u32)
}

/// Compact trait badge for list rows: trait icon with its active unit count next to it.
pub fn trait_count_badge(snapshot: &MetaSnapshot, trait_id: &str, tier: u8, cx: &App) -> Div {
    let tk = tokens(cx);
    h_flex()
        .flex_none()
        .items_center()
        .gap(px(3.))
        .pl(px(1.))
        .pr(px(6.))
        .py(px(1.))
        .rounded_full()
        .bg(tk.fill_secondary)
        .text_size(px(text_size::caption()))
        .font_weight(FontWeight::SEMIBOLD)
        .child(game_icon(snapshot, IconKind::Trait, trait_id, 20., cx))
        .child(trait_unit_count(snapshot, trait_id, tier).to_string())
}

/// Wraps a static chip / icon so hovering it shows the entity's card (no click behaviour).
/// Do not use inside a `link` (links already show the card). `id` must be unique per parent.
pub fn hover_card(id: impl Into<ElementId>, kind: IconKind, entity: &str, child: impl IntoElement) -> Stateful<Div> {
    with_card(div().id(id).flex_none().child(child), kind, entity)
}

/// Clickable wrapper that jumps to `target` (pointer cursor). Hover shows the entity's card with a
/// "click for details" hint; targets without a card (pages, comps) show the plain text `tip`.
/// The mouse-down is swallowed so a surrounding clickable row does not also fire. `id` must be
/// unique per place.
pub fn link_with_tip(id: impl Into<ElementId>, target: NavTarget, child: impl IntoElement, tip: impl Into<SharedString>) -> Stateful<Div> {
    let tip: SharedString = tip.into();
    let entity = entity_of(&target).map(|(kind, id)| (kind, id.to_string()));
    let el = div()
        .id(id)
        .flex_none()
        .cursor_pointer()
        // Hover ring shows what is clickable (static portraits/items never get it).
        .rounded(px(radius::MD))
        .border_1()
        .border_color(transparent_black())
        .hover(|s| s.border_color(rgb(0x8a96ff)))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| {
            // The pinned strip's compact detail must not change the (hidden) main window.
            if !crate::pinned_comps_window::nav_suppressed(window, cx) {
                navigate(target.clone(), cx);
            }
        });
    match entity {
        Some((kind, entity_id)) => with_card_hint(el, kind, &entity_id),
        None => el.tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx)),
    }
    .child(child)
}

/// `link_with_tip` with the standard "Xem chi tiết" fallback tooltip.
pub fn link(id: impl Into<ElementId>, target: NavTarget, child: impl IntoElement) -> Stateful<Div> {
    link_with_tip(id, target, child, "Xem chi tiết")
}

/// Search input state for a lookup page: Esc clears the text (and emits `Change`).
pub fn new_search_input(placeholder: &'static str, window: &mut Window, cx: &mut App) -> Entity<InputState> {
    cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).clean_on_escape())
}

/// The rounded search box shared by the lookup pages; `width` = fixed width, `None` = fill.
pub fn search_box(input: &Entity<InputState>, width: Option<f32>, cx: &App) -> Div {
    div()
        .when_some(width, |d, w| d.w(px(w)).flex_none())
        .rounded(px(radius::MD))
        .bg(tokens(cx).fill_secondary)
        .child(Input::new(input).appearance(false).h(px(32.)).px(px(10.)))
}

/// Empty-list message: "Không có <what> nào khớp với “query”." (or without the query when blank).
pub fn no_results(what: &str, raw_query: &str, cx: &App) -> Div {
    let query = raw_query.trim();
    let text = if query.is_empty() { format!("Không có {what} nào khớp.") } else { format!("Không có kết quả cho “{query}”.") };
    div().flex_none().p(px(12.)).text_color(tokens(cx).text_secondary).child(text)
}

/// "vừa xong", "5 phút trước", "3 giờ trước", "2 ngày trước" for a Unix-ms time.
pub fn time_ago(ms: u64) -> String {
    let minutes = tft_core::metatft_client::now_ms().saturating_sub(ms) / 60_000;
    match minutes {
        0 => "vừa xong".into(),
        1..=59 => format!("{minutes} phút trước"),
        60..=1439 => format!("{} giờ trước", minutes / 60),
        _ => format!("{} ngày trước", minutes / 1440),
    }
}
