//! Keeps the pinned window's compact detail (`CompDetailView::new_compact`) on the pinned comp
//! while it is expanded, fetching that comp's details in the background (disk-cached, so a comp
//! already opened in the app shows at once). "Thử lại" refetches; a comp clicked inside the
//! detail opens in the main window.

use super::{PinnedCompsEvent, PinnedCompsView};
use crate::screens::comps_screen::comps::comp_detail_view::{CompDetailEvent, CompDetailView};
use gpui_kit::*;
use std::rc::Rc;
use tft_core::comp_details::fetch_comp_details;

impl PinnedCompsView {
    /// Expanded with a pinned comp: make sure the detail shows it and its data is loading.
    pub(super) fn sync_detail(&mut self, cx: &mut Context<Self>) {
        let (Some(snapshot), Some(id)) = (self.snapshot.clone(), self.pinned.first().cloned()) else {
            self.detail = None;
            self._detail_events = None;
            return;
        };
        if self.collapsed || !snapshot.comps.iter().any(|c| c.id == id) {
            return;
        }
        let current = self.detail.as_ref().is_some_and(|d| d.read(cx).comp_id() == id);
        if !current {
            let details = self.details.get(&id).cloned();
            let view = cx.new(|cx| CompDetailView::new_compact(snapshot, &id, details, cx));
            self._detail_events = Some(cx.subscribe(&view, |this, _, event: &CompDetailEvent, cx| match event {
                CompDetailEvent::Retry(id) => this.load_details(id.clone(), cx),
                CompDetailEvent::OpenComp(id) => cx.emit(PinnedCompsEvent::Open(id.clone())),
            }));
            self.detail = Some(view);
        }
        self.load_details(id, cx);
    }

    fn load_details(&mut self, id: String, cx: &mut Context<Self>) {
        // Tracked per comp: another pin's fetch finishing must not clear this one's in-flight mark.
        if self.details.contains_key(&id) || !self.loading.insert(id.clone()) {
            return;
        }
        if let Some(detail) = self.detail.as_ref().filter(|d| d.read(cx).comp_id() == id) {
            detail.update(cx, |d, cx| d.set_details(None, None, cx));
        }
        cx.spawn(async move |this, cx| {
            let task_id = id.clone();
            let result = cx.background_spawn(async move { fetch_comp_details(&task_id) }).await;
            this.update(cx, |view, cx| {
                view.loading.remove(&id);
                let (details, error) = match result {
                    Ok(details) => {
                        let details = Rc::new(details);
                        view.details.insert(id.clone(), details.clone());
                        (Some(details), None)
                    }
                    Err(err) => (None, Some(format!("{err:#}"))),
                };
                if let Some(detail) = view.detail.clone().filter(|d| d.read(cx).comp_id() == id) {
                    detail.update(cx, |d, cx| d.set_details(details, error, cx));
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}
