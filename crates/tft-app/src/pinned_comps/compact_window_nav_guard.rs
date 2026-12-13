//! Link clicks inside the compact comp detail of the pinned strip must not navigate: the main
//! window they would change is minimized during a match, so nothing visible would happen and the
//! app would be on another page when shown next. The strip's window registers itself here and
//! `comp_view_parts::link_with_tip` asks before navigating.

use gpui_kit::*;

/// The window of the pinned strip (its id is never reused, so a reopen just overwrites it).
struct CompactWindow(WindowId);

impl Global for CompactWindow {}

/// Marks `window` as a compact window whose links do not navigate.
pub fn register(window: &Window, cx: &mut App) {
    cx.set_global(CompactWindow(window.window_handle().window_id()));
}

/// Whether link clicks in `window` are ignored.
pub fn suppressed(window: &Window, cx: &App) -> bool {
    cx.try_global::<CompactWindow>().is_some_and(|c| c.0 == window.window_handle().window_id())
}
