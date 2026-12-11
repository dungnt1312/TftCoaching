//! Background loading for the playbook modal: one comp's `comp_details` (cached per id in memory,
//! MetaTFT requests are further limited by `http_json_cache`). Answers that belong to older data
//! are dropped. The player's history is shared app-wide (`player_history_cache`).

use super::CompPlaybookModal;
use gpui_kit::*;
use std::rc::Rc;
use tft_core::comp_details::fetch_comp_details;

pub(super) enum DetailLoad {
    Loading,
    Failed(String),
}

impl CompPlaybookModal {
    /// Starts loading the open comp's detail unless it is loaded, loading, or failed (a failure is
    /// retried only through the "Thử lại" button, never every frame).
    pub(super) fn ensure_details(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.comp_id.clone() else { return };
        if self.details.contains_key(&id) || self.detail_state.contains_key(&id) {
            return;
        }
        self.load_details(id, cx);
    }

    pub(super) fn load_details(&mut self, id: String, cx: &mut Context<Self>) {
        self.request_id += 1;
        let request_id = self.request_id;
        self.detail_state.insert(id.clone(), DetailLoad::Loading);
        cx.notify();
        let task_id = id.clone();
        let task = cx.background_spawn(async move { fetch_comp_details(&task_id) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            this.update(cx, |modal, cx| {
                // Season / patch changed while loading: this answer describes old data.
                if request_id <= modal.stale_before_request {
                    return;
                }
                match result {
                    Ok(details) => {
                        modal.details.insert(id.clone(), Rc::new(details));
                        modal.detail_state.remove(&id);
                    }
                    Err(err) => {
                        eprintln!("{err:#}");
                        modal.detail_state.insert(id, DetailLoad::Failed(format!("{err:#}")));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}
