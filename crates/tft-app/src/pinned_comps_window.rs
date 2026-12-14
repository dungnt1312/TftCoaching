//! In-game pinned comp window, like MetaTFT's pinned comp overlay: one pinned comp shown as a
//! strip of its final board (stars, champions, carry items, names). The ˅ button expands it with
//! the compact comp detail (tabs Lên cấp / Trang bị / Tộc/Hệ / Số liệu). GPUI `PopUp` = topmost
//! tool window, frameless, never takes focus; as tall as its content (`pinned_window_fit_height`).
//! `PinnedWindow` opens / closes it and reports its position for prefs.

#[path = "pinned_comps/compact_window_nav_guard.rs"]
mod compact_window_nav_guard;
#[path = "pinned_comps/pinned_comp_detail_loader.rs"]
mod pinned_comp_detail_loader;
#[path = "pinned_comps/pinned_comp_strip.rs"]
mod pinned_comp_strip;
#[path = "pinned_comps/pinned_window_controller.rs"]
mod pinned_window_controller;
#[path = "pinned_comps/pinned_window_fit_height.rs"]
mod pinned_window_fit_height;
#[path = "pinned_comps/pinned_window_card_placement.rs"]
mod pinned_window_card_placement;
#[path = "pinned_comps/pinned_window_hover_card.rs"]
mod pinned_window_hover_card;
#[path = "pinned_comps/pinned_window_no_activate.rs"]
mod pinned_window_no_activate;
#[path = "pinned_comps/pinned_window_origin.rs"]
mod pinned_window_origin;
#[path = "pinned_comps/pinned_window_zoom.rs"]
mod pinned_window_zoom;

// Public entry point for the owner (`app_root_pinned`).
pub use pinned_window_controller::PinnedWindow;
/// Cài đặt > Giao diện > Cỡ overlay.
pub use pinned_window_zoom::{SCALES as OVERLAY_SCALES, scale as overlay_scale, set_scale as set_overlay_scale};
/// The display holding a logical-px origin (placement of the in-game launcher).
pub(crate) use pinned_window_origin::display_holding;
/// Link clicks in the strip's compact detail do not navigate (`comp_view_parts`).
pub(crate) use compact_window_nav_guard::suppressed as nav_suppressed;
/// Hover cards of the pinned window leave it (`entity_hover_card`).
pub(crate) use pinned_window_hover_card::show as show_card_beyond_window;
/// Same never-activating setup for the in-game launcher window.
pub(crate) use pinned_window_no_activate::apply as apply_no_activate;

use crate::design_tokens::{text_size, tokens};
use crate::screens::comps_screen::comps::comp_detail_view::CompDetailView;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use tft_core::comp_details::CompDetails;
use tft_core::meta_snapshot::MetaSnapshot;

/// Narrowest window: the detail's board rows (pill + 9 units + stat) still fit one line.
const MIN_W: f32 = 456.;
/// Opening height before the first fit to the content.
const WINDOW_H: f32 = 110.;
/// Tallest the expanded window grows; the detail scrolls past this.
const MAX_H: f32 = 560.;
/// Smallest window (the empty strip).
const MIN_H: f32 = 40.;
const SCREEN_MARGIN: f32 = 24.;
/// One comp, like MetaTFT: pinning another replaces it.
pub const MAX_PINNED: usize = 1;
/// Global hotkey label shown in the window and in the pin tooltips: `{HOTKEY_LABEL}` prints the
/// current binding of Cài đặt > Phím tắt (the hotkey itself is registered by `global_hotkey`).
pub static HOTKEY_LABEL: PinnedHotkeyLabel = PinnedHotkeyLabel;

pub struct PinnedHotkeyLabel;

impl std::fmt::Display for PinnedHotkeyLabel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match crate::global_hotkey::label(crate::hotkey_binding::HotkeyAction::TogglePinned) {
            Some(label) => f.write_str(&label),
            None => f.write_str("chưa đặt phím tắt"),
        }
    }
}

/// User actions in the window; the owner (AppRoot) handles them.
pub enum PinnedCompsEvent {
    /// "Mở trong app": bring the main window forward on this comp.
    Open(String),
    /// × clicked.
    Close,
    /// Dragged to a new place (save it).
    Moved,
}

pub struct PinnedCompsView {
    snapshot: Option<Rc<MetaSnapshot>>,
    pinned: Vec<String>,
    /// Strip only (MetaTFT's default); kept while the app runs, across Alt+W.
    collapsed: bool,
    /// Size of the resize in flight, so each frame doesn't re-post it.
    fit_request: Rc<Cell<(f32, f32)>>,
    /// Compact detail of the pinned comp, built when first expanded.
    detail: Option<Entity<CompDetailView>>,
    details: HashMap<String, Rc<CompDetails>>,
    /// Comps whose details are being fetched (several can be in flight when the pin changes).
    loading: HashSet<String>,
    _detail_events: Option<Subscription>,
    /// Set while a press drags the window, so its final click is ignored.
    drag: crate::window_drag_mover::DragFlag,
}

impl EventEmitter<PinnedCompsEvent> for PinnedCompsView {}

impl PinnedCompsView {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            snapshot: None,
            pinned: Vec::new(),
            collapsed: true,
            fit_request: Rc::new(Cell::new((0., 0.))),
            detail: None,
            details: HashMap::new(),
            loading: HashSet::new(),
            _detail_events: None,
            drag: Default::default(),
        }
    }

    /// Opens expanded instead (dev screenshots; the user uses the ˄/˅ button).
    pub fn set_collapsed(&mut self, collapsed: bool, cx: &mut Context<Self>) {
        self.collapsed = collapsed;
        self.sync_detail(cx);
    }

    pub fn set_snapshot(&mut self, snapshot: Rc<MetaSnapshot>, cx: &mut Context<Self>) {
        self.snapshot = Some(snapshot.clone());
        if let Some(detail) = &self.detail {
            detail.update(cx, |d, cx| d.set_snapshot(snapshot, cx));
        }
        self.sync_detail(cx);
        cx.notify();
    }

    /// Pinned comp ids in display order (extra ids beyond MAX_PINNED and duplicates are dropped).
    pub fn set_pinned(&mut self, ids: Vec<String>, cx: &mut Context<Self>) {
        let mut kept: Vec<String> = Vec::with_capacity(MAX_PINNED);
        for id in ids {
            if kept.len() < MAX_PINNED && !kept.contains(&id) {
                kept.push(id);
            }
        }
        self.pinned = kept;
        self.sync_detail(cx);
        cx.notify();
    }

    /// Window width in logical px: the strip of the pinned board, the same collapsed or expanded so
    /// the ˅/˄ button stays under the cursor.
    fn width(&self) -> f32 {
        let units = self.snapshot.as_ref().and_then(|s| self.pinned.first().and_then(|id| s.comps.iter().find(|c| &c.id == id))).map_or(0, |c| c.units.len());
        pinned_comp_strip::strip_width(units).max(MIN_W)
    }

    /// A strip button: ignored when the press dragged the window instead.
    fn click(&mut self, event: PinnedCompsEvent, cx: &mut Context<Self>) {
        if !self.drag.take_dragged() {
            cx.emit(event);
        }
    }

    fn toggle_collapsed(&mut self, cx: &mut Context<Self>) {
        self.collapsed = !self.collapsed;
        self.sync_detail(cx);
        cx.notify();
    }
}

impl Render for PinnedCompsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let strip = pinned_comp_strip::strip(self, cx);
        let detail = self.detail.clone().filter(|_| !self.collapsed);
        // Natural-height column; its measured height becomes the window height.
        let content = v_flex().flex_none().max_h(px(MAX_H - 2.)).child(strip).when_some(detail, |d, detail| {
            d.child(v_flex().id("pinned-detail").min_h_0().pl(px(6.)).pb(px(6.)).overflow_y_scrollbar()
                // Inside the scroll box: the scrollbar is drawn over its right edge.
                .child(div().pr(px(10.)).child(detail)))
        });
        let fit_request = self.fit_request.clone();
        let width = self.width();
        v_flex()
            .size_full()
            .border_1()
            .border_color(tk.border)
            .bg(tk.surface)
            .text_color(tk.text)
            .text_size(px(text_size::caption()))
            .overflow_hidden()
            .on_children_prepainted(move |bounds, window, cx| {
                let Some(content) = bounds.first() else { return };
                // + the 1px border above and below.
                let height = pinned_window_fit_height::target_height(f32::from(content.size.height) + 2., MIN_H);
                pinned_window_fit_height::fit_size(width, height, &fit_request, window, cx);
            })
            .child(content)
    }
}
