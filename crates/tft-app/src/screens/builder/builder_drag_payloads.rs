//! What a drag on the team builder carries (GPUI tells drags apart by payload type), and the
//! picture that follows the cursor while dragging: a champion as a hex the size of the board's
//! hexes (what it will look like once dropped), an item at a readable size, both centred on the
//! cursor, with a closed-hand cursor for the whole drag.

use crate::comp_view_parts::cost_color;
use crate::game_icons::{CurrentSnapshot, IconKind, game_icon};
use crate::hex_board_shape::{HEX_RATIO, hex_outline, hex_unit_picture};
use gpui_kit::*;

const ITEM_PREVIEW_PX: f32 = 40.;

/// A champion from the pool (`from: None`) or from a board hex.
#[derive(Clone)]
pub struct DragUnit {
    pub unit: String,
    pub from: Option<usize>,
}

/// An item from the item pool.
#[derive(Clone)]
pub struct DragItem {
    pub item: String,
}

/// The view that follows the cursor. GPUI places its origin at `mouse - grab` (where the press
/// was inside the dragged element), so the picture is offset by `grab` to sit centred on the
/// cursor whatever the source element's size.
pub struct DragPreview {
    kind: IconKind,
    id: String,
    /// Board hex width (champion previews only).
    hex_w: f32,
    grab: Point<Pixels>,
}

impl DragPreview {
    pub fn unit(drag: &DragUnit, hex_w: f32, grab: Point<Pixels>, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            kind: IconKind::Champion,
            id: drag.unit.clone(),
            hex_w,
            grab,
        })
    }

    pub fn item(drag: &DragItem, grab: Point<Pixels>, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            kind: IconKind::Item,
            id: drag.item.clone(),
            hex_w: 0.,
            grab,
        })
    }
}

impl Render for DragPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The drag inherits the source's cursor (pointer / open hand); show a closed hand instead.
        if cx.active_drag_cursor_style() != Some(CursorStyle::ClosedHand) {
            cx.set_active_drag_cursor_style(CursorStyle::ClosedHand, window);
        }
        let Some(snapshot) = cx.try_global::<CurrentSnapshot>().map(|s| s.0.clone()) else {
            return div().into_any_element();
        };
        let (w, h, picture) = match self.kind {
            IconKind::Champion => {
                let (w, h) = (self.hex_w, self.hex_w * HEX_RATIO);
                let hex = div()
                    .relative()
                    .size_full()
                    .child(hex_unit_picture(&snapshot, &self.id, w, cx))
                    .child(hex_outline(cost_color(snapshot.unit_cost(&self.id)), 3.));
                (w, h, hex.into_any_element())
            }
            _ => (
                ITEM_PREVIEW_PX,
                ITEM_PREVIEW_PX,
                game_icon(&snapshot, self.kind, &self.id, ITEM_PREVIEW_PX, cx).into_any_element(),
            ),
        };
        div()
            .child(
                div()
                    .absolute()
                    .left(self.grab.x - px(w / 2.))
                    .top(self.grab.y - px(h / 2.))
                    .w(px(w))
                    .h(px(h))
                    .opacity(0.9)
                    .child(picture),
            )
            .into_any_element()
    }
}
