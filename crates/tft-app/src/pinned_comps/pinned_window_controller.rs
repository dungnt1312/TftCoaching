//! Owns the OS window of the mini view (the view entity itself is owned by the caller).

use super::{WINDOW_H, SCREEN_MARGIN, PinnedCompsView, pinned_window_no_activate, pinned_window_origin, pinned_window_zoom};
use gpui_kit::*;

#[derive(Default)]
pub struct PinnedWindow {
    handle: Option<AnyWindowHandle>,
    opening: bool,
    /// Close/toggle arrived while the open was in flight: close as soon as it completes.
    close_when_opened: bool,
}

impl PinnedWindow {
    pub fn is_open(&self) -> bool {
        self.handle.is_some()
    }

    /// Opens the window (at `origin` in logical px if still on a display, else top-right of the
    /// primary display) or closes it when already open. While an open is in flight the toggle
    /// flips whether the window closes right after opening.
    pub fn toggle(this: &Entity<Self>, view: Entity<PinnedCompsView>, origin: Option<(f32, f32)>, cx: &mut App) {
        if this.read(cx).opening {
            this.update(cx, |w, _| w.close_when_opened = !w.close_when_opened);
            return;
        }
        // Closed something → done; nothing was really open (none, or a stale handle) → open.
        if !Self::close(this, cx) {
            Self::open(this, view, origin, cx);
        }
    }

    /// Closes the window if open; `false` when there was no live window (a stale handle whose
    /// window the user already closed is dropped too). Mid-open it schedules the close and
    /// returns `true`.
    pub fn close(this: &Entity<Self>, cx: &mut App) -> bool {
        if this.read(cx).opening {
            this.update(cx, |w, _| w.close_when_opened = true);
            return true;
        }
        let handle = this.update(cx, |w, _| w.handle.take());
        super::pinned_window_hover_card::close(cx);
        handle.is_some_and(|handle| handle.update(cx, |_, window, _| window.remove_window()).is_ok())
    }

    /// Current window origin in logical px, for persisting in prefs.
    pub fn origin(&self, cx: &mut App) -> Option<(f32, f32)> {
        let handle = self.handle?;
        // The window measures in its own zoomed pixels; prefs keep the display's.
        let zoom = pinned_window_zoom::scale();
        handle.update(cx, |_, window, _| window.bounds()).ok().map(|b| (f32::from(b.origin.x) * zoom, f32::from(b.origin.y) * zoom))
    }

    fn open(this: &Entity<Self>, view: Entity<PinnedCompsView>, origin: Option<(f32, f32)>, cx: &mut App) {
        let width = view.read(cx).width();
        let (origin, display_id) = pinned_window_origin::resolve_origin(origin, width * pinned_window_zoom::scale(), SCREEN_MARGIN, cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(origin, size(px(width), px(WINDOW_H))))),
            display_id,
            kind: WindowKind::PopUp,
            titlebar: None,
            focus: false,
            // Dev screenshots: created hidden, then shown off every monitor (below).
            show: !crate::offscreen_capture_mode::enabled(),
            is_movable: true,
            is_resizable: false,
            ..Default::default()
        };
        this.update(cx, |w, _| {
            w.opening = true;
            w.close_when_opened = false;
        });
        // The view entity lives in the App, so the window can adopt it directly.
        let opening = cx.open_window(options, move |window, cx| {
            pinned_window_no_activate::apply(window);
            super::compact_window_nav_guard::register(window, cx);
            if crate::offscreen_capture_mode::enabled() {
                crate::offscreen_capture_mode::show_offscreen_sized(window, None);
            }
            view
        });
        let this = this.clone();
        cx.spawn(async move |cx| {
            let result = opening.await;
            cx.update(|cx| {
                // Outside `open_window`: the window must be free to take the size change.
                if let Some(raw) = result.as_ref().ok().and_then(|handle| handle.update(cx, |_, window, _| crate::window_drag_mover::raw_handle(window)).ok().flatten()) {
                    pinned_window_zoom::attach(raw, cx);
                }
                let close_now = this.update(cx, |w, _| {
                    w.opening = false;
                    match result {
                        Ok(handle) => w.handle = Some(handle.into()),
                        Err(err) => eprintln!("Không mở được cửa sổ đội hình đã ghim: {err:#}"),
                    }
                    std::mem::take(&mut w.close_when_opened)
                });
                if close_now {
                    Self::close(&this, cx);
                }
            })
        })
        .detach();
    }
}
