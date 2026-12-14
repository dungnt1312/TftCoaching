//! Small building blocks shared by the list rows and the detail tabs. Everything returns a
//! concrete `Div` / `Stateful<Div>` (GPUI closures cannot capture `impl IntoElement` returns).

use crate::app_navigation::NavTarget;
use crate::comp_view_parts::{link, link_with_tip, section_label};
use crate::design_tokens::{radius, text_size, tokens};
use crate::game_icons::{IconKind, game_icon};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use tft_core::meta_snapshot::{Difficulty, MetaSnapshot};

/// Wraps `child` in an identified element with a text tooltip.
pub fn tip(id: impl Into<ElementId>, child: impl IntoElement, text: impl Into<SharedString>) -> Stateful<Div> {
    let text: SharedString = text.into();
    div().id(id).flex_none().child(child).tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(text.clone()).build(window, cx))
}

/// Item icon: tooltip = name, click opens the item page; `scope` keeps element ids unique per place of use.
pub fn item_icon(snapshot: &MetaSnapshot, scope: &str, item: &str, size: f32, cx: &App) -> Stateful<Div> {
    link_with_tip(
        SharedString::from(format!("{scope}-item-{item}")),
        NavTarget::Item(item.to_string()),
        game_icon(snapshot, IconKind::Item, item, size, cx),
        format!("{} · Xem chi tiết", snapshot.item_name(item)),
    )
}

/// Wraps any chip / row so a click opens that champion's page.
pub fn unit_link(scope: &str, unit: &str, child: impl IntoElement) -> Stateful<Div> {
    link(SharedString::from(format!("{scope}-ulink-{unit}")), NavTarget::Unit(unit.to_string()), child)
}

/// Wraps any chip / row so a click opens that trait's page.
pub fn trait_link(scope: &str, trait_id: &str, child: impl IntoElement) -> Stateful<Div> {
    link(SharedString::from(format!("{scope}-tlink-{trait_id}")), NavTarget::Trait(trait_id.to_string()), child)
}

/// Titled block of the detail panel (never shrunk by the scrolling column).
pub fn section(title: &str, cx: &App) -> Div {
    v_flex().flex_none().gap(px(6.)).child(section_label(title.to_string(), cx))
}

/// Muted one-line text.
pub fn muted(text: impl Into<SharedString>, cx: &App) -> Div {
    div().text_size(px(text_size::caption())).text_color(tokens(cx).text_secondary).child(text.into())
}

/// Horizontal bar filled `frac` (0..1); grows with its row up to `max_width` px (never clips).
pub fn bar(frac: f64, max_width: f32, color: Hsla, cx: &App) -> Div {
    let tk = tokens(cx);
    div().flex_1().min_w(px(32.)).max_w(px(max_width)).h(px(8.)).rounded_full().bg(tk.fill_secondary).child(div().h_full().w(relative(frac.clamp(0., 1.) as f32)).rounded_full().bg(color))
}

/// "lvl 6" (MetaTFT slang for the reroll level) → "Reroll 6"; other labels ("Fast 8") unchanged.
pub fn levelling_label(raw: &str) -> String {
    let trimmed = raw.trim();
    match trimmed.get(..4) {
        Some(prefix) if prefix.eq_ignore_ascii_case("lvl ") => format!("Reroll {}", trimmed[4..].trim()),
        _ => trimmed.to_string(),
    }
}

/// Non-shrinking muted text (stat tails next to bars must not be clipped or wrapped).
pub fn muted_fixed(text: impl Into<SharedString>, cx: &App) -> Div {
    muted(text, cx).flex_none().whitespace_nowrap()
}

/// Pill used for the small facts next to a comp title (levelling, tags).
pub fn pill(text: impl Into<SharedString>, cx: &App) -> Div {
    let tk = tokens(cx);
    div()
        .flex_none()
        .px(px(7.))
        .py(px(1.))
        .rounded(px(radius::MD))
        .bg(tk.fill_secondary)
        .text_size(px(text_size::micro()))
        .text_color(tk.text_secondary)
        .child(text.into())
}

pub fn difficulty_color(level: Difficulty, cx: &App) -> Hsla {
    let tk = tokens(cx);
    match level {
        Difficulty::Easy => tk.success,
        Difficulty::Medium => tk.warning,
        Difficulty::Hard => tk.danger,
    }
}

/// Average-place difference below which a trend is considered flat.
pub const TREND_EPSILON: f64 = 0.05;

/// Chevron up (improving) / down (getting worse) with a tooltip, or `None` when flat/unknown.
pub fn trend_arrow(id: SharedString, delta: Option<f64>, cx: &App) -> Option<Stateful<Div>> {
    let tk = tokens(cx);
    let delta = delta.filter(|d| d.abs() >= TREND_EPSILON)?;
    let (glyph, color, text) = if delta < 0. {
        ("chevron-up", tk.success, format!("Đang lên: hạng TB 3 ngày gần đây tốt hơn {:.2}", -delta))
    } else {
        ("chevron-down", tk.danger, format!("Đang xuống: hạng TB 3 ngày gần đây tệ hơn {:.2}", delta))
    };
    Some(tip(id, div().text_color(color).child(crate::ui::ui_button::button_icon(glyph, 13.)), text))
}

/// Wrapping row.
pub fn wrap_row(gap: f32) -> Div {
    h_flex().flex_wrap().items_center().gap(px(gap))
}

#[cfg(test)]
mod tests {
    use super::levelling_label;

    #[test]
    fn levelling_labels() {
        assert_eq!(levelling_label("lvl 6"), "Reroll 6");
        assert_eq!(levelling_label("LVL 5"), "Reroll 5");
        assert_eq!(levelling_label("Fast 8"), "Fast 8");
        assert_eq!(levelling_label(""), "");
        assert_eq!(levelling_label("Ă"), "Ă");
    }
}
