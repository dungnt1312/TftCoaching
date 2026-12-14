//! Hover cards of the pinned window, shown outside it. GPUI keeps a tooltip inside its window, and the
//! collapsed strip is far shorter than a champion's card, so the card was cut off.
//!
//! In the pinned window the tooltip itself is an empty view that only says "shown" / "gone"
//! (`show`). The card is the content of a second small window (`CardWindow`): topmost, never active,
//! zoomed like the overlay, and transparent to the pointer. It is opened with the first card, then
//! kept parked outside every monitor between cards (opening a window takes too long for a hover)
//! and closed with the overlay. A card is laid out and sized while parked, then moved into place,
//! so it never shows half drawn. Placement is in `pinned_window_card_placement`.

use super::pinned_window_card_placement::{self as placement, native};
use super::{pinned_window_no_activate, pinned_window_zoom};
use crate::window_drag_mover::raw_handle;
use gpui_kit::*;

/// Size the window opens with (logical px); the card sets the real one.
const FIRST_SIZE: (f32, f32) = (330., 200.);

#[derive(Clone)]
struct Card {
    view: AnyView,
    /// The tooltip that opened it: a late "gone" of an older one must not hide a newer card.
    owner: EntityId,
    /// Raw handle of the pinned window the card belongs to.
    strip: isize,
    /// The pointer when the card opened, in screen pixels.
    cursor: (i32, i32),
}

/// The card window and what it must show.
#[derive(Default)]
struct CardHost {
    window: Option<WindowHandle<CardWindow>>,
    opening: bool,
    card: Option<Card>,
}

impl Global for CardHost {}

struct CardWindow;

impl Render for CardWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let card = cx.try_global::<CardHost>().and_then(|h| h.card.clone());
        let raw = raw_handle(window);
        let owner = card.as_ref().map(|c| c.owner);
        div().size_full().flex().flex_col().items_start().on_children_prepainted(move |bounds, window, cx| {
            let (Some(content), Some(raw), Some(owner)) = (bounds.first(), raw, owner) else { return };
            let scale = window.scale_factor();
            let wanted = ((f32::from(content.size.width) * scale).ceil() as i32, (f32::from(content.size.height) * scale).ceil() as i32);
            settle_later(raw, owner, wanted, cx);
        }).children(card.map(|c| div().flex_none().child(c.view)))
    }
}

/// After the frame: the parked window takes the card's size first (which draws it again), and once
/// it has that size it moves next to the strip.
fn settle_later(raw: isize, owner: EntityId, size: (i32, i32), cx: &App) {
    cx.spawn(async move |cx| {
        let Some(card) = cx.update(|cx| cx.try_global::<CardHost>().and_then(|h| h.card.clone())).filter(|c| c.owner == owner) else { return };
        // Not inside `cx.update`: the size change re-enters the window proc, and GPUI drops it while
        // the app is borrowed.
        if native::client_size(raw) != Some(size) {
            native::set_client_size(raw, size);
        } else if let Some((strip, screen)) = native::strip_and_screen(card.strip) {
            // Dev screenshots: the overlay is parked left of the monitors, its card must stay there too.
            let screen = if crate::offscreen_capture_mode::enabled() { placement::Rect { left: strip.left - 600, top: strip.top - 600, right: strip.right, bottom: strip.bottom + 900 } } else { screen };
            native::move_client_to(raw, placement::card_position(strip, screen, card.cursor, size));
        }
    })
    .detach();
}

/// For a tooltip builder in the pinned window: shows `view` in the card window and returns the empty
/// view GPUI gets as the tooltip.
pub fn show(view: AnyView, window: &Window, cx: &mut App) -> AnyView {
    let tooltip = cx.new(|cx| {
        let owner = cx.entity_id();
        cx.on_release(move |_, cx| hide(owner, cx)).detach();
        Empty
    });
    if let (Some(strip), Some(cursor)) = (raw_handle(window), native::cursor()) {
        let card = Card { view, owner: tooltip.entity_id(), strip, cursor };
        cx.default_global::<CardHost>().card = Some(card);
        refresh(cx);
    }
    tooltip.into()
}

fn hide(owner: EntityId, cx: &mut App) {
    let host = cx.default_global::<CardHost>();
    if host.card.as_ref().is_some_and(|c| c.owner == owner) {
        host.card = None;
        park(cx);
    }
}

/// Moves the window out of sight (a task: see `settle_later`).
fn park(cx: &mut App) {
    let Some(handle) = cx.default_global::<CardHost>().window else { return };
    let Some(raw) = handle.update(cx, |_, window, cx| {
        cx.notify();
        raw_handle(window)
    }).ok().flatten() else { return };
    cx.foreground_executor().spawn(async move { native::park(raw) }).detach();
}

/// Draws the current card, opening the window when there is none.
fn refresh(cx: &mut App) {
    let host = cx.default_global::<CardHost>();
    if host.opening {
        return;
    }
    if let Some(handle) = host.window {
        if handle.update(cx, |_, _, cx| cx.notify()).is_ok() {
            return;
        }
        cx.default_global::<CardHost>().window = None;
    }
    open(cx);
}

fn open(cx: &mut App) {
    cx.default_global::<CardHost>().opening = true;
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(0.), px(0.)), size(px(FIRST_SIZE.0), px(FIRST_SIZE.1))))),
        kind: WindowKind::PopUp,
        titlebar: None,
        focus: false,
        // Parked before it is shown for the first time.
        show: false,
        is_movable: false,
        is_resizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    let opening = cx.open_window(options, |window, cx| {
        pinned_window_no_activate::apply(window);
        cx.new(|_| CardWindow)
    });
    cx.spawn(async move |cx| {
        let result = opening.await;
        let raw = cx.update(|cx| {
            let host = cx.default_global::<CardHost>();
            host.opening = false;
            match result {
                Ok(handle) => {
                    host.window = Some(handle);
                    let raw = handle.update(cx, |_, window, _| raw_handle(window)).ok().flatten()?;
                    pinned_window_zoom::attach_card(raw, cx);
                    Some(raw)
                }
                Err(err) => {
                    eprintln!("Không mở được cửa sổ thẻ thông tin: {err:#}");
                    None
                }
            }
        });
        if let Some(raw) = raw {
            native::park(raw);
            cx.update(refresh);
        }
    })
    .detach();
}

/// The pinned window closes: its card window goes too.
pub fn close(cx: &mut App) {
    let host = cx.default_global::<CardHost>();
    host.card = None;
    if let Some(handle) = host.window.take() {
        handle.update(cx, |_, window, _| window.remove_window()).ok();
    }
}
