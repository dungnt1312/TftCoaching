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
#[path = "pinned_comps/pinned_window_no_activate.rs"]
mod pinned_window_no_activate;
#[path = "pinned_comps/pinned_window_origin.rs"]
mod pinned_window_origin;

// Public entry point for the owner (`app_root_pinned`).
pub use pinned_window_controller::PinnedWindow;
/// The display holding a logical-px origin (placement of the in-game launcher).
pub(crate) use pinned_window_origin::display_holding;
/// Link clicks in the strip's compact detail do not navigate (`comp_view_parts`).
pub(crate) use compact_window_nav_guard::suppressed as nav_suppressed;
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

/// Fits the strip of a 10-unit board and the detail's board rows (pill + units + stat).
const WINDOW_W: f32 = 600.;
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
    /// "Bỏ ghim" clicked.
    Unpin(String),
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
    /// Height of the resize in flight, so each frame doesn't re-post it.
    fit_request: Rc<Cell<f32>>,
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
            fit_request: Rc::new(Cell::new(0.)),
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
            d.child(v_flex().id("pinned-detail").min_h_0().px(px(8.)).pb(px(8.)).overflow_y_scrollbar().child(detail))
        });
        let fit_request = self.fit_request.clone();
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
                pinned_window_fit_height::fit_size(WINDOW_W, height, &fit_request, window, cx);
            })
            .child(content)
    }
}
