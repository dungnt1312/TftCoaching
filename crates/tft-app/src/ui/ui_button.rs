//! App buttons, compact and light (Lens skin): Sm 24px / Md 28px, radius 6, 12/13 medium labels.
//! - Primary: neutral fill + line, the one main action of a view (Lưu, Gửi). No accent-filled buttons:
//!   the accent only marks what is selected.
//! - Secondary: outlined (1px line on the page), plain actions (Thử lại, Xem thêm, Làm mới).
//! - Selected: the active option of a toggle group (tabs, regions, windows, filters): accent text +
//!   accent line on `selected`, the same look as the comps filter chips. Inactive options use Secondary.
//! - Ghost: no fill or line (toolbar / header icon buttons); Danger: red text action.
//! Hover one step darker, disabled 45% opacity. Icon buttons are round, `ink`, 30px with 20px icons
//! (sm 24px / 16px).
//!
//! App standard: every action button leads with a small icon (`button_icon`, 13px in Sm, 15px in Md)
//! before its label; compact header/toolbar actions are icon-only ghost buttons (16px icon) with a tooltip.
//! Toggle options stay text-only: `Selected` when active, `Secondary` otherwise.

use crate::app_assets::AppIcon;
use crate::design_tokens::{radius, text_size, tokens};
use gpui_kit::component::Icon;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    Secondary,
    /// Active option of a toggle group.
    Selected,
    Ghost,
    Danger,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonSize {
    Sm,
    Md,
}

/// Lens disabled state: `opacity: .45`, no hover, not clickable.
const DISABLED_OPACITY: f32 = 0.45;

/// `<Button variant size iconOnly disabled>`; children (icon, label) are added by the caller.
pub fn ui_button(id: impl Into<ElementId>, variant: ButtonVariant, size: ButtonSize, icon_only: bool, disabled: bool, cx: &App) -> Stateful<Div> {
    let tk = tokens(cx);
    let (h, font, pad) = match size {
        ButtonSize::Md => (28., text_size::body(), 12.),
        ButtonSize::Sm => (24., text_size::caption(), 9.),
    };
    let clear = transparent_black();
    // (fill, line, text); every variant draws a 1px line so sizes match side by side.
    let (bg, line, fg) = match variant {
        ButtonVariant::Primary => (tk.fill_secondary, tk.fill_pressed, tk.text),
        ButtonVariant::Secondary => (clear, tk.border, tk.text),
        ButtonVariant::Selected => (tk.selected, tk.accent_text, tk.accent_text),
        ButtonVariant::Ghost => (clear, clear, tk.text),
        ButtonVariant::Danger => (clear, clear, tk.danger),
    };
    div()
        .id(id)
        .flex()
        .flex_none()
        .h(px(h))
        .items_center()
        .justify_center()
        .gap(px(5.))
        .when(icon_only, |d| d.w(px(h)))
        .when(!icon_only, |d| d.px(px(pad)))
        .rounded(px(radius::MD))
        .border_1()
        .border_color(line)
        .bg(bg)
        .text_color(fg)
        .text_size(px(font))
        .line_height(px(text_size::scaled(16.)))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .when(disabled, |d| d.opacity(DISABLED_OPACITY))
        .when(!disabled, |d| {
            d.cursor_pointer().hover(move |s| match variant {
                ButtonVariant::Primary => s.bg(tk.fill_pressed),
                ButtonVariant::Secondary => s.bg(tk.hover).border_color(tk.fill_pressed),
                ButtonVariant::Selected => s.bg(tk.fill_pressed),
                ButtonVariant::Ghost | ButtonVariant::Danger => s.bg(tk.fill_secondary),
            })
        })
}

/// Icon inside a button (Lens compact: 16px).
pub fn button_icon(name: &'static str, size: f32) -> Icon {
    Icon::from(AppIcon(name)).size(px(size))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum IconButtonVariant {
    Ghost,
    Secondary,
}

/// `<IconButton icon variant size tone>` as a Lens icon button.
pub fn ui_icon_button(
    id: impl Into<ElementId>,
    icon: &'static str,
    variant: IconButtonVariant,
    size: ButtonSize,
    danger: bool,
    disabled: bool,
    cx: &App,
) -> Stateful<Div> {
    let tk = tokens(cx);
    let (box_px, icon_px) = match size {
        ButtonSize::Md => (30., 20.),
        ButtonSize::Sm => (24., 16.),
    };
    let secondary = variant == IconButtonVariant::Secondary;
    let idle = if danger {
        tk.danger
    } else if size == ButtonSize::Sm && !secondary {
        tk.text_secondary
    } else {
        tk.text
    };
    div()
        .id(id)
        .flex()
        .flex_none()
        .size(px(box_px))
        .items_center()
        .justify_center()
        .rounded_full()
        .when(secondary, |d| d.bg(tk.fill_secondary))
        .text_color(idle)
        .child(button_icon(icon, icon_px))
        .when(disabled, |d| d.opacity(DISABLED_OPACITY))
        .when(!disabled, |d| {
            d.cursor_pointer().hover(move |s| {
                let s = if secondary { s.bg(tk.fill_pressed) } else { s };
                // Ghost icons get the ghost buttons' hover fill: small ones are already
                // `text_secondary`, so a colour change alone showed nothing.
                let s = if secondary { s } else { s.bg(tk.fill_secondary) };
                if danger { s } else { s.text_color(tk.text) }
            })
        })
}
