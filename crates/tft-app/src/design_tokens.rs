//! Visual tokens: the legacy app's colour *roles* (`--fb-blue`, `--surface`, `--border`, … from
//! `src/renderer/styles.css`) skinned with the **Lens UI Kit** palette (`tokens.json`), compact density.
//! Layout and structure stay the legacy ones; only the look follows Lens:
//! - surface / ink / line only; no tinted backgrounds (legacy `*-soft` fills → `fill-secondary`);
//! - `accent` is the only brand fill, `accent-text` for blue text/links, `danger` for destructive text;
//! - floating layers on `surface-raised` over `scrim`, toasts on `inverse-surface`.
//!
//! Custom-drawn UI reads `tokens(cx)`; gpui-component widgets get the same palette from
//! `assets/lens-theme.json` (`apply_app_theme`).

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::theme::{Theme, ThemeMode, ThemeSet};
use gpui_kit::*;
use std::rc::Rc;

const THEME_JSON: &str = include_str!("../assets/lens-theme.json");

/// Lens type scale, compact density (body 13/18, caption 12/16, micro 11/14, headline 14/18, title 20/25),
/// times the user's font-size setting (`set_font_scale`, Cài đặt > Giao diện > Cỡ chữ).
pub mod text_size {
    use std::sync::atomic::{AtomicU32, Ordering};

    /// Font scale as f32 bits; 1.0 by default.
    static SCALE: AtomicU32 = AtomicU32::new(0x3f80_0000);

    /// The choices offered in the settings: (scale, label).
    pub const SCALES: [(f32, &str); 4] = [(0.9, "Nhỏ"), (1.0, "Vừa"), (1.1, "Lớn"), (1.2, "Rất lớn")];

    /// Sets the app-wide font scale (clamped to the offered range); windows re-render on their next frame.
    pub fn set_font_scale(scale: f32) {
        SCALE.store(scale.clamp(0.8, 1.3).to_bits(), Ordering::Relaxed);
    }

    pub fn font_scale() -> f32 {
        f32::from_bits(SCALE.load(Ordering::Relaxed))
    }

    /// `base` px at the current scale (for the few hand-sized labels that should follow the setting).
    pub fn scaled(base: f32) -> f32 {
        (base * font_scale()).round()
    }

    pub fn micro() -> f32 {
        scaled(11.)
    }
    pub fn caption() -> f32 {
        scaled(12.)
    }
    pub fn body() -> f32 {
        scaled(13.)
    }
    pub fn headline() -> f32 {
        scaled(14.)
    }
    pub fn title() -> f32 {
        scaled(20.)
    }
}

/// Lens compact radii (`radius-md` / `radius-lg` / `radius-xl`).
pub mod radius {
    pub const MD: f32 = 6.;
    pub const LG: f32 = 10.;
}

/// Lens compact TopBar height; window caption buttons; legacy sidebar widths (structure kept).
pub const HEADER_H: f32 = 40.;
pub const WINDOW_CONTROLS_W: f32 = 126.;
pub const SIDEBAR_W: f32 = 210.;
pub const SIDEBAR_COLLAPSED_W: f32 = 64.;

pub struct Tokens {
    /// `accent` — primary button fill, checked controls, unread/count accents.
    pub fb_blue: Hsla,
    /// `accent-pressed`.
    pub fb_blue_hover: Hsla,
    /// `accent-text` — blue text, links, focus ring.
    pub accent_text: Hsla,
    /// `on-accent`.
    pub white: Hsla,
    /// `surface` — page, bars, sidebar (legacy `--surface`, `--canvas`, `--surface-subtle`).
    pub surface: Hsla,
    pub canvas: Hsla,
    pub surface_subtle: Hsla,
    /// `surface-raised` — dialogs, menus.
    pub surface_raised: Hsla,
    /// `fill-secondary` — secondary buttons, inputs, selected/hover rows (legacy `*-soft`, `--hover`).
    pub fill_secondary: Hsla,
    /// `fill-pressed` — hover/press of `fill-secondary` (legacy `--surface-strong`, `--selected`).
    pub fill_pressed: Hsla,
    /// `line` — every 1px hairline (legacy `--border`, `--border-strong`, `--divider`).
    pub border: Hsla,
    pub border_strong: Hsla,
    pub divider: Hsla,
    /// `ink` / `ink-muted`.
    pub text: Hsla,
    pub text_secondary: Hsla,
    pub text_tertiary: Hsla,
    pub text_strong_secondary: Hsla,
    pub text_disabled: Hsla,
    /// `control-off` — switch track when off.
    pub track: Hsla,
    /// `online` (success), legacy warning (Lens has none), `danger`, `badge` (count pills).
    pub success: Hsla,
    pub warning: Hsla,
    pub danger: Hsla,
    pub danger_hover: Hsla,
    pub badge: Hsla,
    /// Legacy hover / selected backgrounds → `fill-secondary` / `fill-pressed`.
    pub hover: Hsla,
    pub selected: Hsla,
    /// `scrim` behind dialogs.
    pub scrim: Hsla,
    /// Toast: `inverse-surface`, `inverse-ink`, `inverse-accent`.
    pub toast_bg: Hsla,
    pub toast_ink: Hsla,
    pub toast_accent: Hsla,
    /// Windows caption buttons (hover = fill-secondary, close keeps the OS red).
    pub window_control_hover: Hsla,
    pub window_control_active: Hsla,
    pub window_close_hover: Hsla,
    pub window_close_active: Hsla,
}

fn hex(value: u32) -> Hsla {
    rgb(value).into()
}

fn with_alpha(value: u32, alpha: f32) -> Hsla {
    let mut c: Hsla = rgb(value).into();
    c.a = alpha;
    c
}

fn light() -> Tokens {
    let (surface, fill, pressed, line, ink, muted) = (0xffffff, 0xefefef, 0xdbdbdb, 0xdbdbdb, 0x000000, 0x6b6b6b);
    Tokens {
        fb_blue: hex(0x4150f7),
        fb_blue_hover: hex(0x3240d6),
        accent_text: hex(0x4150f7),
        white: hex(0xffffff),
        surface: hex(surface),
        canvas: hex(surface),
        surface_subtle: hex(surface),
        surface_raised: hex(0xffffff),
        fill_secondary: hex(fill),
        fill_pressed: hex(pressed),
        border: hex(line),
        border_strong: hex(line),
        divider: hex(line),
        text: hex(ink),
        text_secondary: hex(muted),
        text_tertiary: hex(muted),
        text_strong_secondary: hex(ink),
        text_disabled: hex(muted),
        track: hex(0x8e8e8e),
        success: hex(0x1f9d3f),
        warning: hex(0xb66a00),
        danger: hex(0xd92636),
        danger_hover: hex(0xb81f2d),
        badge: hex(0xe0243a),
        // Lighter than `selected` so a hovered row never looks selected.
        hover: hex(0xf6f6f6),
        selected: hex(fill),
        scrim: with_alpha(0x000000, 0.65),
        toast_bg: hex(0x262626),
        toast_ink: hex(0xffffff),
        toast_accent: hex(0x8a96ff),
        window_control_hover: hex(fill),
        window_control_active: hex(pressed),
        window_close_hover: hex(0xc42b1c),
        window_close_active: hex(0xb22a1b),
    }
}

fn dark() -> Tokens {
    let (surface, fill, pressed, line, ink, muted) = (0x000000, 0x2e2e2e, 0x3c3c3c, 0x363636, 0xf5f5f5, 0xa8a8a8);
    Tokens {
        fb_blue: hex(0x4150f7),
        fb_blue_hover: hex(0x5a67ff),
        accent_text: hex(0x8a96ff),
        white: hex(0xffffff),
        surface: hex(surface),
        canvas: hex(surface),
        surface_subtle: hex(surface),
        surface_raised: hex(0x1f1f1f),
        fill_secondary: hex(fill),
        fill_pressed: hex(pressed),
        border: hex(line),
        border_strong: hex(line),
        divider: hex(line),
        text: hex(ink),
        text_secondary: hex(muted),
        text_tertiary: hex(muted),
        text_strong_secondary: hex(ink),
        text_disabled: hex(muted),
        track: hex(0x5c5c5c),
        success: hex(0x2fbf55),
        warning: hex(0xe5a83b),
        danger: hex(0xff6b78),
        danger_hover: hex(0xff8a94),
        badge: hex(0xe0243a),
        // Lighter than `selected` so a hovered row never looks selected.
        hover: hex(0x1a1a1a),
        selected: hex(fill),
        scrim: with_alpha(0x000000, 0.72),
        toast_bg: hex(0xefefef),
        toast_ink: hex(0x000000),
        toast_accent: hex(0x3240d6),
        window_control_hover: hex(fill),
        window_control_active: hex(pressed),
        window_close_hover: hex(0xc42b1c),
        window_close_active: hex(0xb22a1b),
    }
}

/// Tokens of the active theme mode.
pub fn tokens(cx: &App) -> &'static Tokens {
    use std::sync::OnceLock;
    static LIGHT: OnceLock<Tokens> = OnceLock::new();
    static DARK: OnceLock<Tokens> = OnceLock::new();
    if cx.theme().mode.is_dark() { DARK.get_or_init(dark) } else { LIGHT.get_or_init(light) }
}

/// Theme switching (header sun/moon button + Settings > Giao diện > Chủ đề) is hidden in this phase:
/// light mode still needs a UI/UX pass, so the app always starts dark. Flip to `true` to bring it back.
pub const THEME_SWITCH_ENABLED: bool = false;

/// Installs the Lens palette into gpui-component's theme (both modes) and switches to `mode`.
pub fn apply_app_theme(mode: ThemeMode, cx: &mut App) {
    let set: ThemeSet = match serde_json::from_str(THEME_JSON) {
        Ok(set) => set,
        Err(err) => {
            eprintln!("lens-theme.json invalid: {err}");
            return;
        }
    };
    Theme::change(mode, None, cx);
    for config in set.themes {
        Theme::global_mut(cx).apply_config(&Rc::new(config));
    }
    Theme::change(mode, None, cx);
    // Always-visible, draggable scrollbar thumbs (default `Scrolling` fades out, so users saw no thumb to grab).
    // Must go through set_scrollbar_mode: it projects the mode onto the base theme the scrollbar paints from.
    Theme::set_scrollbar_mode(gpui_kit::component::scroll::ScrollbarMode::Always, cx);
}

/// The one tier/grade palette (S..D) used by every page (comps, units, items, traits, augments
/// fallbacks). Red S is the MetaTFT convention; danger red stays for text only (trend, "Khó").
pub fn grade_color(letter: char) -> Hsla {
    rgb(match letter.to_ascii_uppercase() {
        'S' => 0xff6b6b,
        'A' => 0xff9f43,
        'B' => 0xf6c445,
        'C' => 0x6fcf97,
        _ => 0x8a949e,
    })
    .into()
}
