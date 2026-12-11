//! "Biến động" page: which comps are rising / falling inside the current patch, and how the
//! meta moved since the previous patch. The previous patch's snapshot is read from disk and
//! diffed off the UI thread when a snapshot arrives; the result is cached until the next one.

use gpui_kit::component::scroll::ScrollableElement as _;
use crate::design_tokens::tokens;
use gpui_kit::component::v_flex;
use gpui_kit::*;
use std::rc::Rc;
use tft_core::meta_shift_diff::{CompTrends, MetaShift, comp_trends, diff_snapshots};
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::previous_patch_snapshot_store::load_previous_patch;

#[path = "meta_shift/mod.rs"]
mod meta_shift;
use meta_shift::sections::{diff_section, no_previous_note, trend_section};

/// Previous-patch lookup state for the current snapshot.
enum PreviousPatch {
    Loading,
    Missing,
    /// Previous snapshot + the diff computed against it.
    Ready(Box<(MetaSnapshot, MetaShift)>),
}

pub struct MetaShiftScreen {
    snapshot: Option<Rc<MetaSnapshot>>,
    trends: CompTrends,
    previous: PreviousPatch,
    /// Bumped per `set_snapshot`; a background result for an older generation is dropped.
    generation: u64,
}

impl MetaShiftScreen {
    pub fn new(_window: &mut Window, _cx: &mut Context<Self>) -> Self {
        Self { snapshot: None, trends: CompTrends::default(), previous: PreviousPatch::Loading, generation: 0 }
    }

    pub fn set_snapshot(&mut self, snapshot: Rc<MetaSnapshot>, cx: &mut Context<Self>) {
        self.generation += 1;
        let generation = self.generation;
        self.trends = comp_trends(&snapshot);
        self.previous = PreviousPatch::Loading;
        // `Rc` is not `Send`: the worker gets its own copy of the snapshot.
        let current: MetaSnapshot = (*snapshot).clone();
        self.snapshot = Some(snapshot);
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { load_previous_patch(&current).map(|previous| {
                    let shift = diff_snapshots(&current, &previous);
                    Box::new((previous, shift))
                }) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                this.previous = match result {
                    Some(ready) => PreviousPatch::Ready(ready),
                    None => PreviousPatch::Missing,
                };
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// No search box on this page.
    pub fn focus_search(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
    }
}

impl Render for MetaShiftScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let Some(snapshot) = self.snapshot.clone() else {
            return div().size_full().p(px(24.)).text_color(tk.text_secondary).child("Đang tải dữ liệu...").into_any_element();
        };
        let diff = match &self.previous {
            PreviousPatch::Loading => no_previous_note(true, cx),
            PreviousPatch::Missing => no_previous_note(false, cx),
            PreviousPatch::Ready(ready) => diff_section(&snapshot, &ready.0, &ready.1, cx),
        };
        v_flex()
            .id("meta-shift-screen")
            .size_full()
            .overflow_y_scrollbar()
            .pr(px(crate::ui::ui_layout::SCROLL_GUTTER))
            .gap(px(20.))
            .child(trend_section(&snapshot, &self.trends, cx))
            .child(diff)
            .into_any_element()
    }
}
