//! Chooses where the small topmost windows (mini strip, in-game launcher) open. GPUI only keeps
//! a requested position when it names the display that holds it (otherwise the window falls
//! back to the primary display's default 1536x1095 centred bounds), so every placement here
//! carries the id of the display the origin is on.

use gpui_kit::*;

/// Margin that must stay inside a display so the title strip remains reachable.
const VISIBLE_MARGIN: f32 = 40.;

/// Index of the first display bounds containing `probe` (monitor removed / resolution change → `None`).
pub fn display_index_containing(displays: &[Bounds<Pixels>], probe: Point<Pixels>) -> Option<usize> {
    displays.iter().position(|b| b.contains(&probe))
}

/// The display (id) holding `origin` (logical px) with `margin` to spare, if any.
pub fn display_holding(origin: (f32, f32), margin: f32, cx: &App) -> Option<DisplayId> {
    let (x, y) = origin;
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    let displays = cx.displays();
    let bounds: Vec<Bounds<Pixels>> = displays.iter().map(|d| d.bounds()).collect();
    display_index_containing(&bounds, point(px(x + margin), px(y + margin))).map(|i| displays[i].id())
}

/// Remembered origin when it is still on a connected display, otherwise the top-right of the
/// primary display; always with the display the window must open on.
pub fn resolve_origin(saved: Option<(f32, f32)>, window_w: f32, screen_margin: f32, cx: &App) -> (Point<Pixels>, Option<DisplayId>) {
    if let Some((x, y)) = saved {
        if let Some(id) = display_holding((x, y), VISIBLE_MARGIN, cx) {
            return (point(px(x), px(y)), Some(id));
        }
    }
    match cx.primary_display() {
        Some(d) => {
            let b = d.bounds();
            (point(b.origin.x + b.size.width - px(window_w + screen_margin), b.origin.y + px(80.)), Some(d.id()))
        }
        None => (point(px(40.), px(80.)), None),
    }
}

#[cfg(test)]
mod tests {
    // Explicit imports: a glob of `gpui_kit` would shadow the `#[test]` attribute.
    use super::display_index_containing;
    use gpui_kit::{Bounds, Pixels, point, px, size};

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(w), px(h)))
    }

    #[test]
    fn finds_the_display_holding_the_point() {
        let displays = [rect(0., 0., 1920., 1080.), rect(1920., 0., 2560., 1440.)];
        assert_eq!(display_index_containing(&displays, point(px(100.), px(100.))), Some(0));
        assert_eq!(display_index_containing(&displays, point(px(2000.), px(50.))), Some(1));
        assert_eq!(display_index_containing(&displays, point(px(-500.), px(50.))), None);
    }
}
