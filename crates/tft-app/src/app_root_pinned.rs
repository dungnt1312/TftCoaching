//! AppRoot glue for pinned comps: the shared pinned list (`pinned_comps_state`) is persisted in
//! UI prefs, mirrored into the always-on-top mini window (`pinned_comps_window`), and Alt+W
//! (global) shows / hides that window at its remembered position.

use crate::app_navigation::NavTarget;
use crate::app_root::AppRoot;
use crate::pinned_comps_state::{PinnedComps, pinned_ids, set_pinned_ids, toggle_pinned};
use crate::pinned_comps_window::{PinnedCompsEvent, PinnedCompsView, PinnedWindow};
use gpui_kit::*;
use std::rc::Rc;
use tft_core::meta_snapshot::MetaSnapshot;

/// Mini window view + its window controller, owned by `AppRoot`.
pub struct PinnedSupport {
    pub view: Entity<PinnedCompsView>,
    pub window: Entity<PinnedWindow>,
    _subscriptions: Vec<Subscription>,
}

impl PinnedSupport {
    /// Restores the pinned list from prefs and wires mini-window events + list changes to `AppRoot`.
    pub fn new(saved_ids: Vec<String>, window: &mut Window, cx: &mut Context<AppRoot>) -> Self {
        let view = cx.new(PinnedCompsView::new);
        let controller = cx.new(|_| PinnedWindow::default());
        view.update(cx, |v, cx| v.set_pinned(saved_ids.clone(), cx));
        set_pinned_ids(saved_ids, cx);
        let events = cx.subscribe_in(&view, window, |root, _, event: &PinnedCompsEvent, window, cx| match event {
            PinnedCompsEvent::Open(id) => {
                // During a match the app is minimized: show it over the game like Alt+Q does.
                if root.in_game.active() {
                    root.show_in_game_app(window, cx);
                } else {
                    window.activate_window();
                }
                root.go_to(NavTarget::Comp(id.clone()), window, cx);
            }
            PinnedCompsEvent::Unpin(id) => toggle_pinned(id, cx),
            PinnedCompsEvent::Close => root.close_pinned_window(cx),
            PinnedCompsEvent::Moved => root.remember_pinned_origin(cx),
        });
        let changes = cx.observe_global_in::<PinnedComps>(window, |root, _, cx| root.on_pinned_changed(cx));
        // Dev screenshots: `TFT_CAPTURE=1 TFT_OPEN_PINNED=1|expanded` opens the pinned window
        // (off every screen, see `offscreen_capture_mode`) once the meta has loaded.
        if crate::offscreen_capture_mode::enabled() {
            if let Ok(mode) = std::env::var("TFT_OPEN_PINNED") {
                view.update(cx, |v, cx| v.set_collapsed(mode != "expanded", cx));
                cx.spawn(async |root, cx| {
                    cx.background_executor().timer(std::time::Duration::from_secs(3)).await;
                    root.update(cx, |root, cx| root.toggle_pinned_window(cx)).ok();
                })
                .detach();
            }
        }
        Self { view, window: controller, _subscriptions: vec![events, changes] }
    }
}

impl AppRoot {
    /// New meta: refresh the mini window and drop pins of comps that left it (new patch / season),
    /// so they don't take up one of the `MAX_PINNED` slots invisibly.
    pub(crate) fn push_snapshot_to_pinned(&self, snapshot: &Rc<MetaSnapshot>, cx: &mut Context<Self>) {
        self.pinned_comps.view.update(cx, |v, cx| v.set_snapshot(snapshot.clone(), cx));
        let ids = pinned_ids(cx);
        let kept: Vec<String> = ids.iter().filter(|id| snapshot.comps.iter().any(|c| &c.id == *id)).cloned().collect();
        if kept.len() != ids.len() {
            set_pinned_ids(kept, cx);
        }
    }

    /// Pinned list changed ("Ghim" button, "Bỏ ghim" in the mini window): persist + refresh views.
    fn on_pinned_changed(&mut self, cx: &mut Context<Self>) {
        let ids = pinned_ids(cx);
        self.prefs.pinned_comps = ids.clone();
        self.save_prefs();
        self.pinned_comps.view.update(cx, |v, cx| v.set_pinned(ids, cx));
        // The comps page shows "Ghim" / "Bỏ ghim" from the global.
        self.screens.comps.update(cx, |_, cx| cx.notify());
    }

    /// Alt+W (global): show the mini window where it was last left, or hide it.
    pub(crate) fn toggle_pinned_window(&mut self, cx: &mut Context<Self>) {
        // In-game mode sets its "opened it myself" mark after this call; a user toggle clears it.
        self.in_game.strip_toggled_by_user();
        if self.pinned_comps.window.read(cx).is_open() {
            self.close_pinned_window(cx);
        } else {
            let origin = self.prefs.pinned_window_origin.map(|[x, y]| (x, y));
            PinnedWindow::toggle(&self.pinned_comps.window, self.pinned_comps.view.clone(), origin, cx);
        }
    }

    pub(crate) fn close_pinned_window(&mut self, cx: &mut Context<Self>) {
        // Closed by hand (×) or at match end: nothing left for in-game mode to close.
        self.in_game.strip_toggled_by_user();
        self.remember_pinned_origin(cx);
        PinnedWindow::close(&self.pinned_comps.window, cx);
    }

    /// Saves the mini window's position (if open) so the next Alt+W reopens it there.
    pub(crate) fn remember_pinned_origin(&mut self, cx: &mut Context<Self>) {
        let origin = self.pinned_comps.window.update(cx, |w, cx| w.origin(cx));
        if let Some((x, y)) = origin {
            self.prefs.pinned_window_origin = Some([x, y]);
            self.save_prefs();
        }
    }
}
