//! Background prefetch of every comp's detail (augment filter + search suggestions use
//! them; the disk cache in `http_json_cache` keeps MetaTFT requests to one per comp per 3 hours and
//! makes the "Triển khai" modal open instantly). Answers requested before the season/patch changed
//! are dropped (request id check).

use crate::screens::comps_screen::CompsScreen;
use gpui_kit::*;
use std::rc::Rc;
use tft_core::comp_details::fetch_comp_details;

/// Pause between two prefetched comps.
const PREFETCH_PAUSE_MS: u64 = 250;

/// A comp whose detail is being prefetched.
pub enum DetailState {
    Loading,
}

impl CompsScreen {
    /// Pre-loads every comp's detail in the background, one request at a time with a
    /// short pause (cached ones come straight from disk), so filters see them and the modal opens instantly.
    /// Started on each new snapshot; a newer snapshot cancels the older run.
    pub(crate) fn prefetch_details(&mut self, cx: &mut Context<Self>) {
        let Some(snapshot) = self.snapshot.clone() else { return };
        self.prefetch_generation += 1;
        let generation = self.prefetch_generation;
        self.prefetching = true;
        // List order first (what the user sees), then the other mainstream comps, then the
        // situational ones (hidden by default, but a picked champion / item lists them too).
        let mut ids: Vec<String> = self.view.iter().map(|&i| snapshot.comps[i].id.clone()).collect();
        for comp in snapshot.comps.iter().filter(|c| !c.situational).chain(snapshot.comps.iter().filter(|c| c.situational)) {
            if !ids.contains(&comp.id) {
                ids.push(comp.id.clone());
            }
        }
        cx.spawn(async move |this, cx| {
            for id in ids {
                // Stop when superseded; skip comps already loaded / loading / failed.
                let start = this.update(cx, |screen, cx| {
                    if screen.prefetch_generation != generation {
                        return None;
                    }
                    if screen.details.contains_key(&id) || screen.detail_state.contains_key(&id) {
                        return Some(None);
                    }
                    screen.request_id += 1;
                    screen.detail_state.insert(id.clone(), DetailState::Loading);
                    cx.notify();
                    Some(Some(screen.request_id))
                });
                let request_id = match start {
                    Ok(Some(Some(request_id))) => request_id,
                    Ok(Some(None)) => continue,
                    _ => return,
                };
                let task_id = id.clone();
                let result = cx.background_spawn(async move { fetch_comp_details(&task_id) }).await;
                let keep_going = this
                    .update(cx, |screen, cx| {
                        // Another season / patch / queue: the answer describes a different comp.
                        if request_id <= screen.stale_before_request {
                            return false;
                        }
                        // Superseded by a refresh of the same patch: still keep this answer, the
                        // newer run skipped the comp because it was loading here.
                        match result {
                            Ok(details) => {
                                screen.details.insert(id.clone(), Rc::new(details));
                                screen.detail_state.remove(&id);
                                // An item / augment filter can now match this comp too.
                                screen.refresh_facts_of(&id);
                            }
                            // A prefetch failure is not shown as an error: opening the comp retries it.
                            Err(err) => {
                                eprintln!("{err:#}");
                                screen.detail_state.remove(&id);
                            }
                        }
                        cx.notify();
                        screen.prefetch_generation == generation
                    })
                    .unwrap_or(false);
                if !keep_going {
                    return;
                }
                // Gentle on MetaTFT (and on the UI): a short pause between comps.
                cx.background_executor().timer(std::time::Duration::from_millis(PREFETCH_PAUSE_MS)).await;
            }
            let _ = this.update(cx, |screen, cx| {
                if screen.prefetch_generation == generation {
                    screen.prefetching = false;
                    cx.notify();
                }
            });
        })
        .detach();
    }

}
