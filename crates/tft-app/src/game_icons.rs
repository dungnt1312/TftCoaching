//! Game art in the UI: `game_icon` draws a champion / item / trait / augment icon from the local
//! icon cache (`tft_core::icon_cache`), or a lettered placeholder while it is not downloaded yet.
//! `IconStore` (a GPUI global) knows which icons are on disk so rendering never touches the
//! network or retries missing files every frame.

use crate::comp_view_parts::cost_color;
use crate::design_tokens::{radius, tokens};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
pub use tft_core::icon_cache::IconKind;
use tft_core::augment_icon_tint::{tint_jobs, tinted_icon_path};
use tft_core::icon_cache::{icon_path, icon_stem};
use tft_core::meta_snapshot::MetaSnapshot;

#[derive(Default)]
pub struct IconStore {
    available: HashSet<(IconKind, String)>,
    /// Augment id -> its rarity-tinted icon (silver / gold / prismatic, like MetaTFT), once built.
    tinted_augments: HashMap<String, PathBuf>,
    /// Champion icon stems whose hexagon-cut portrait is on disk (`champion_hex_portrait`).
    hex_portraits: HashSet<String>,
}

impl Global for IconStore {}

impl IconStore {
    /// Replaces the set of icons known to be on disk.
    pub fn set_available(available: HashSet<(IconKind, String)>, cx: &mut App) {
        cx.default_global::<IconStore>().available = available;
    }

    /// Records the rarity-tinted augment icons that exist on disk (see `tinted_augment_work`).
    pub fn set_tinted_augments(tinted: HashMap<String, PathBuf>, cx: &mut App) {
        cx.default_global::<IconStore>().tinted_augments = tinted;
    }

    /// Records the champion portraits cut to the board hexagon that exist on disk.
    pub fn set_hex_portraits(stems: Vec<String>, cx: &mut App) {
        cx.default_global::<IconStore>().hex_portraits = stems.into_iter().collect();
    }

    fn tinted_augment(id: &str, cx: &App) -> Option<PathBuf> {
        cx.try_global::<IconStore>().and_then(|s| s.tinted_augments.get(id).cloned())
    }

    fn has(kind: IconKind, stem: &str, cx: &App) -> bool {
        cx.try_global::<IconStore>().is_some_and(|s| s.available.contains(&(kind, stem.to_string())))
    }
}

/// Work for the background tint pass: the `build_tinted` job list plus (augment id, tinted file)
/// pairs to check afterwards. `Send`, so it can leave the UI thread.
pub fn tinted_augment_work(snapshot: &MetaSnapshot) -> (Vec<(String, String)>, Vec<(String, PathBuf)>) {
    let wanted = snapshot
        .augments
        .iter()
        .filter(|(_, a)| !a.rarity.is_empty())
        .filter_map(|(id, a)| Some((id.clone(), tinted_icon_path(&icon_stem(snapshot, IconKind::Augment, id)?, &a.rarity))))
        .collect();
    (tint_jobs(snapshot), wanted)
}

/// Square icon of `size` px. Champions get a cost-coloured border (like the game);
/// placeholders show the first letters of the name.
pub fn game_icon(snapshot: &MetaSnapshot, kind: IconKind, id: &str, size: f32, cx: &App) -> Div {
    let tk = tokens(cx);
    // Augments: the rarity-coloured icon (what MetaTFT and the Loi page show) once it is built;
    // the raw game art is a flat purple glow.
    if kind == IconKind::Augment {
        if let Some(path) = IconStore::tinted_augment(id, cx) {
            return div().flex().flex_none().size(px(size)).child(img(path).size_full().object_fit(ObjectFit::Contain));
        }
    }
    let stem = icon_stem(snapshot, kind, id);
    let on_disk = stem.as_deref().is_some_and(|s| IconStore::has(kind, s, cx));
    let name = match kind {
        IconKind::Champion => snapshot.unit_name(id),
        IconKind::Item => snapshot.item_name(id),
        IconKind::Trait => snapshot.trait_name(id),
        IconKind::Augment => snapshot.augment_name(id),
    };
    let initials: String = name.chars().filter(|c| c.is_alphanumeric()).take(2).collect();
    let icon = div()
        .flex()
        .flex_none()
        .size(px(size))
        .items_center()
        .justify_center()
        .overflow_hidden()
        .rounded(px(if kind == IconKind::Trait { size / 2. } else { radius::MD }))
        .bg(tk.fill_secondary)
        .when(kind == IconKind::Champion, |d| d.border_2().border_color(cost_color(snapshot.unit_cost(id))))
        .map(|d| match (on_disk, stem) {
            (true, Some(stem)) => d.child(img(icon_path(kind, &stem)).size_full().object_fit(ObjectFit::Cover)),
            _ => d.text_size(px((size * 0.34).max(9.))).text_color(tk.text_secondary).child(initials),
        });
    // Set mechanic: units that must be unlocked in-game get a round lock badge hanging off the
    // top-left corner (MetaTFT style). It sits in a wrapper so the icon's own clipping keeps it whole.
    if kind == IconKind::Champion && size >= 24. && snapshot.units.get(id).is_some_and(|u| u.unlock.is_some()) {
        return div().relative().flex_none().size(px(size)).child(icon).child(lock_badge(size));
    }
    icon
}

/// Round navy lock badge with a white ring, overlapping the top-left corner of a locked champion's icon.
fn lock_badge(size: f32) -> Div {
    let s = (size * 0.44).clamp(14., 22.);
    let offset = -(s * 0.3).round();
    div()
        .absolute()
        .left(px(offset))
        .top(px(offset))
        .size(px(s))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .border_2()
        .border_color(rgb(0xf2f4f8))
        .bg(rgb(0x24398c))
        .shadow_md()
        .text_color(rgb(0xffffff))
        .child(crate::ui::ui_button::button_icon("lock", (s * 0.55).round()))
}

/// A champion's portrait cut to the board hexagon (transparent outside it), filling its parent,
/// once built; `None` before that (callers fall back to a square `game_icon`).
pub fn hex_portrait(snapshot: &MetaSnapshot, id: &str, cx: &App) -> Option<Img> {
    let stem = icon_stem(snapshot, IconKind::Champion, id)?;
    cx.try_global::<IconStore>()
        .is_some_and(|s| s.hex_portraits.contains(&stem))
        .then(|| img(tft_core::champion_hex_portrait::hex_portrait_path(&stem)).size_full().object_fit(ObjectFit::Fill))
}

/// `game_icon` that shows the entity's hover card. `scope` keeps the element id unique per place of
/// use (include a row/index part when the same entity can appear twice in one parent). Do not nest
/// inside a `link` (the link already shows the card): use plain `game_icon` there.
pub fn game_icon_card(snapshot: &MetaSnapshot, kind: IconKind, id: &str, size: f32, scope: &str, cx: &App) -> Stateful<Div> {
    let el = div().id(SharedString::from(format!("{scope}-card-{id}"))).flex_none().child(game_icon(snapshot, kind, id, size, cx));
    crate::entity_hover_card::with_card(el, kind, id)
}

/// The installed meta snapshot as a GPUI global, so hover cards (built lazily inside tooltip
/// closures) can read names/stats without threading an `Rc` through every helper.
pub struct CurrentSnapshot(pub std::rc::Rc<MetaSnapshot>);

impl Global for CurrentSnapshot {}
