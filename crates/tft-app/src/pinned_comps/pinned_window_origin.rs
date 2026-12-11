//! Chooses where the mini window opens: the remembered origin when it is still on a connected
//! display, otherwise the top-right of the primary display.

use gpui_kit::*;

/// Margin that must stay inside a display so the title strip remains reachable.
const VISIBLE_MARGIN: f32 = 40.;

pub fn resolve_origin(saved: Option<(f32, f32)>, window_w: f32, screen_margin: f32, cx: &App) -> Point<Pixels> {
    if let Some((x, y)) = saved.filter(|(x, y)| x.is_finite() && y.is_finite()) {
        // Window top-left plus a margin must be on some display (monitor removed / resolution change).
        let probe = point(px(x + VISIBLE_MARGIN), px(y + VISIBLE_MARGIN));
        if cx.displays().iter().any(|d| d.bounds().contains(&probe)) {
            return point(px(x), px(y));
        }
    }
    cx.primary_display()
        .map(|d| {
            let b = d.bounds();
            point(b.origin.x + b.size.width - px(window_w + screen_margin), b.origin.y + px(80.))
        })
        .unwrap_or(point(px(40.), px(80.)))
}
