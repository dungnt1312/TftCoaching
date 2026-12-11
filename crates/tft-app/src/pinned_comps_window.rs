//! Always-on-top mini window for pinned comps (GPUI `PopUp` = topmost tool window, frameless,
//! never takes focus). `PinnedCompsView` renders up to `MAX_PINNED` pinned comps and emits
//! `PinnedCompsEvent`s; `PinnedWindow` opens / closes it and reports its position for prefs.

#[path = "pinned_comps/pinned_comp_card.rs"]
mod pinned_comp_card;
#[path = "pinned_comps/pinned_window_controller.rs"]
mod pinned_window_controller;
#[path = "pinned_comps/pinned_window_no_activate.rs"]
mod pinned_window_no_activate;
#[path = "pinned_comps/pinned_window_origin.rs"]
mod pinned_window_origin;

// Public entry point for the owner (`app_root_pinned`).
pub use pinned_window_controller::PinnedWindow;

use gpui_kit::component::scroll::ScrollableElement as _;
use crate::design_tokens::{text_size, tokens};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, ui_button};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use std::rc::Rc;
use tft_core::meta_snapshot::MetaSnapshot;

const WINDOW_W: f32 = 360.;
const WINDOW_H: f32 = 560.;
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
}

impl EventEmitter<PinnedCompsEvent> for PinnedCompsView {}

impl PinnedCompsView {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self { snapshot: None, pinned: Vec::new() }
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

    fn header(&self, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        h_flex()
            .h(px(30.))
            .flex_none()
            .items_center()
            .border_b_1()
            .border_color(tk.border)
            // Only the title strip drags; the × stays clickable.
            .child(
                h_flex()
                    .flex_1()
                    .h_full()
                    .px(px(10.))
                    .items_center()
                    .window_control_area(WindowControlArea::Drag)
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("Đội hình đã ghim"))
                    .child(div().ml_auto().text_color(tk.text_secondary).text_size(px(text_size::micro())).child(format!("{HOTKEY_LABEL} ẩn"))),
            )
            .child(
                ui_button("pinned-close", ButtonVariant::Ghost, ButtonSize::Sm, true, false, cx)
                    .mx(px(2.))
                    .child(crate::ui::ui_button::button_icon("close", 14.))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(PinnedCompsEvent::Close))),
            )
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
                .p(px(14.))
                .text_color(tk.text_secondary)
                .child(format!("Chưa ghim đội hình nào. Bấm \"Ghim\" ở trang Đội hình (tối đa {MAX_PINNED})."))
                .into_any_element()
        } else {
            v_flex().id("pinned-body").flex_1().min_h_0().gap(px(8.)).p(px(8.)).overflow_y_scrollbar().children(cards).into_any_element()
        };
        v_flex()
            .size_full()
            .border_1()
            .border_color(tk.border)
            .bg(tk.surface)
            .text_color(tk.text)
            .text_size(px(text_size::caption()))
            .overflow_hidden()
            .child(self.header(cx))
            .child(body)
    }
}
