//! Always-on-top mini window for pinned comps (GPUI `PopUp` = topmost tool window, frameless,
//! never takes focus). `PinnedCompsView` renders up to `MAX_PINNED` pinned comps and emits
//! `PinnedCompsEvent`s; `PinnedWindow` opens / closes it and reports its position for prefs.

#[path = "pinned_comps/pinned_comp_card.rs"]
mod pinned_comp_card;
#[path = "pinned_comps/pinned_window_controller.rs"]
mod pinned_window_controller;
#[path = "pinned_comps/pinned_window_fit_height.rs"]
mod pinned_window_fit_height;
#[path = "pinned_comps/pinned_window_header.rs"]
mod pinned_window_header;
#[path = "pinned_comps/pinned_window_no_activate.rs"]
mod pinned_window_no_activate;
#[path = "pinned_comps/pinned_window_origin.rs"]
mod pinned_window_origin;

// Public entry point for the owner (`app_root_pinned`).
pub use pinned_window_controller::PinnedWindow;

use gpui_kit::component::scroll::ScrollableElement as _;
use crate::design_tokens::{text_size, tokens};
use gpui_kit::component::v_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::cell::Cell;
use std::rc::Rc;
use tft_core::meta_snapshot::MetaSnapshot;

// Compact like MetaTFT's in-game overlay: narrow, and only as tall as its content (see
// `pinned_window_fit_height`); `WINDOW_H` is just the opening size before the first fit.
const WINDOW_W: f32 = 288.;
const WINDOW_H: f32 = 240.;
/// Tallest the window grows (3 big comps); the cards scroll past this.
const MAX_H: f32 = 480.;
const HEADER_H: f32 = 28.;
const SCREEN_MARGIN: f32 = 24.;
/// Max comps shown / pinnable at once.
pub const MAX_PINNED: usize = 3;
/// Global hotkey label shown in the mini window (the hotkey itself is registered by the owner).
pub const HOTKEY_LABEL: &str = "Alt+W";

/// User actions in the mini window; the owner (AppRoot) handles them.
pub enum PinnedCompsEvent {
    /// Title / "Mở" clicked: bring the main window forward on this comp.
    Open(String),
    /// "Bỏ ghim" clicked.
    Unpin(String),
    /// Header × clicked.
    Close,
}

pub struct PinnedCompsView {
    snapshot: Option<Rc<MetaSnapshot>>,
    pinned: Vec<String>,
    /// Shrunk to the title bar (kept while the app runs, across Alt+W).
    collapsed: bool,
    /// Height of the resize in flight, so each frame doesn't re-post it.
    fit_request: Rc<Cell<f32>>,
}

impl EventEmitter<PinnedCompsEvent> for PinnedCompsView {}

impl PinnedCompsView {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self { snapshot: None, pinned: Vec::new(), collapsed: false, fit_request: Rc::new(Cell::new(0.)) }
    }

    /// Starts collapsed to the title bar (dev screenshots; the user uses the ˄/˅ button).
    pub fn set_collapsed(&mut self, collapsed: bool) {
        self.collapsed = collapsed;
    }

    pub fn set_snapshot(&mut self, snapshot: Rc<MetaSnapshot>, cx: &mut Context<Self>) {
        self.snapshot = Some(snapshot);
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
        cx.notify();
    }
}

impl Render for PinnedCompsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        // Ids missing from the snapshot (new patch) are skipped.
        let cards: Vec<Stateful<Div>> = match &self.snapshot {
            Some(snapshot) => {
                let snapshot = snapshot.clone();
                self.pinned
                    .iter()
                    .filter_map(|id| snapshot.comps.iter().find(|c| &c.id == id))
                    .map(|comp| pinned_comp_card::comp_card(&snapshot, comp, cx))
                    .collect()
            }
            None => Vec::new(),
        };
        let body = if cards.is_empty() {
            div()
                .p(px(10.))
                .text_color(tk.text_secondary)
                .child(format!("Chưa ghim đội hình nào. Bấm \"Ghim\" ở trang Đội hình (tối đa {MAX_PINNED})."))
                .into_any_element()
        } else {
            // Shrinks (and scrolls) only once the content passes MAX_H.
            v_flex().id("pinned-body").min_h_0().gap(px(6.)).p(px(6.)).overflow_y_scrollbar().children(cards).into_any_element()
        };
        // Natural-height column; its measured height becomes the window height.
        let content = v_flex().flex_none().max_h(px(MAX_H - 2.)).child(self.header(cx)).when(!self.collapsed, |d| d.child(body));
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
                let height = pinned_window_fit_height::target_height(f32::from(content.size.height) + 2., HEADER_H + 2.);
                pinned_window_fit_height::fit_size(WINDOW_W, height, &fit_request, window, cx);
            })
            .child(content)
    }
}
