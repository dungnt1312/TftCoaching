//! Which comps are pinned, as a GPUI global shared by the comps page "Ghim" button, the mini
//! window and `AppRoot` (which observes it to save prefs and refresh the mini window).

use crate::pinned_comps_window::MAX_PINNED;
use gpui_kit::*;

/// Pinned comp ids, oldest first.
#[derive(Default, Clone)]
pub struct PinnedComps(pub Vec<String>);

impl Global for PinnedComps {}

pub fn pinned_ids(cx: &App) -> Vec<String> {
    cx.try_global::<PinnedComps>().map(|p| p.0.clone()).unwrap_or_default()
}

pub fn is_pinned(id: &str, cx: &App) -> bool {
    cx.try_global::<PinnedComps>().is_some_and(|p| p.0.iter().any(|x| x == id))
}

/// Replaces the pinned list (observers of the global are notified).
pub fn set_pinned_ids(ids: Vec<String>, cx: &mut App) {
    if cx.has_global::<PinnedComps>() {
        cx.update_global::<PinnedComps, _>(|p, _| p.0 = ids);
    } else {
        cx.set_global(PinnedComps(ids));
    }
}

/// Unpins a pinned comp, or pins it (the oldest pin is dropped beyond `MAX_PINNED`).
pub fn toggle_pinned(id: &str, cx: &mut App) {
    let mut ids = pinned_ids(cx);
    if let Some(pos) = ids.iter().position(|x| x == id) {
        ids.remove(pos);
    } else {
        ids.push(id.to_string());
        if ids.len() > MAX_PINNED {
            ids.remove(0);
        }
    }
    set_pinned_ids(ids, cx);
}
