//! `ExplorerScreen` state changes: editing the query and the debounced, off-thread fetch.
//! A newer request supersedes an older one: replacing `fetch_task` cancels a pending debounce
//! timer and `request_id` drops the response of a request already on the wire.

use super::super::ExplorerScreen;
use super::ExplorerView;
use gpui_kit::*;
use std::rc::Rc;
use std::time::Duration;
use tft_core::metatft_explorer_client::fetch_explorer;
use tft_core::metatft_explorer_query::{ExplorerQuery, UnitCond};
use tft_core::metatft_explorer_result::comps_of_boards;
use tft_core::metatft_explorer_splits::SplitKind;

/// Clicks within this window collapse into one request.
const DEBOUNCE: Duration = Duration::from_millis(350);

/// A condition of the query (one chip).
#[derive(Clone, Copy)]
pub enum Cond {
    Unit(usize),
    Item(usize),
    Trait(usize),
    Level,
}

impl ExplorerScreen {
    pub(crate) fn add_unit(&mut self, id: &str, min_star: u8, cx: &mut Context<Self>) {
        self.query.set_unit(id, min_star);
        self.query_changed(cx);
    }

    pub(crate) fn add_item(&mut self, item: &str, on_unit: Option<&str>, cx: &mut Context<Self>) {
        self.query.add_item(item, on_unit);
        self.query_changed(cx);
    }

    pub(crate) fn add_trait(&mut self, id: &str, min_tier: u8, max_tier: u8, cx: &mut Context<Self>) {
        self.query.set_trait(id, min_tier, max_tier);
        self.query_changed(cx);
    }

    /// Pins every item of a build on `unit` (one request; duplicates = copy count).
    pub(crate) fn add_build(&mut self, unit: &str, items: &[String], cx: &mut Context<Self>) {
        self.query.add_item_set(unit, items);
        self.query_changed(cx);
    }

    /// Board size of the exact-comps table; the other tables come back from the disk cache.
    pub(crate) fn set_comp_size(&mut self, size: u8, cx: &mut Context<Self>) {
        if size != self.options.comp_size {
            self.options.comp_size = size;
            self.fetch(Duration::ZERO, cx);
        }
    }

    /// "Phân tích thêm" split; only the picked one is fetched (the rest come from the cache).
    pub(crate) fn set_split(&mut self, split: SplitKind, cx: &mut Context<Self>) {
        if split != self.options.split {
            self.options.split = split;
            self.fetch(Duration::ZERO, cx);
        }
    }

    pub(crate) fn set_level(&mut self, level: Option<u8>, cx: &mut Context<Self>) {
        self.query.level = level;
        self.query_changed(cx);
    }

    pub(crate) fn remove(&mut self, cond: Cond, cx: &mut Context<Self>) {
        let q = &mut self.query;
        match cond {
            Cond::Unit(i) if i < q.units.len() => {
                let removed = q.units.remove(i).id;
                // An item pinned on a removed unit would silently turn into a different filter.
                q.drop_items_on(&removed);
            }
            Cond::Item(i) if i < q.items.len() => drop(q.items.remove(i)),
            Cond::Trait(i) if i < q.traits.len() => drop(q.traits.remove(i)),
            Cond::Level => q.level = None,
            _ => return,
        }
        self.query_changed(cx);
    }

    /// "Có" ↔ "Không có" of one chip.
    pub(crate) fn toggle_excluded(&mut self, cond: Cond, cx: &mut Context<Self>) {
        let q = &mut self.query;
        match cond {
            Cond::Unit(i) => {
                let Some(unit) = q.units.get(i).cloned() else { return };
                q.put_unit(UnitCond { excluded: !unit.excluded, ..unit });
            }
            Cond::Item(i) => {
                let Some(item) = q.items.get_mut(i) else { return };
                item.excluded = !item.excluded;
            }
            Cond::Trait(i) => {
                let Some(t) = q.traits.get_mut(i) else { return };
                t.excluded = !t.excluded;
            }
            Cond::Level => return,
        }
        self.query_changed(cx);
    }

    pub(crate) fn clear_query(&mut self, cx: &mut Context<Self>) {
        self.load_query(ExplorerQuery::default(), cx);
    }

    /// Replaces the whole query (a saved / recent filter set, or "Xoá hết").
    pub(crate) fn load_query(&mut self, query: ExplorerQuery, cx: &mut Context<Self>) {
        self.query = query;
        self.query_changed(cx);
    }

    /// Cycles a unit's star level 1★ → 2★ → 3★ → 1★ (click on the chip); the rest stays.
    pub(crate) fn cycle_unit_star(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(unit) = self.query.units.get_mut(index) {
            unit.min_star = unit.min_star % 3 + 1;
            self.query_changed(cx);
        }
    }

    pub(crate) fn query_changed(&mut self, cx: &mut Context<Self>) {
        self.picker = None;
        self.bookmarks_open = false;
        self.fetch(DEBOUNCE, cx);
    }

    /// Adds a loaded query to "Gần đây" (not for queries preset by the screenshot script).
    fn record_recent(&mut self, query: &ExplorerQuery) {
        if std::env::var_os("TFT_EXPLORER_QUERY").is_none() && self.bookmarks.record_recent(query) {
            if let Err(err) = self.bookmarks.save() {
                eprintln!("explorer recent filters: {err:#}");
            }
        }
    }

    /// Loads the current query for the current rank/day filter after `delay`.
    pub(crate) fn fetch(&mut self, delay: Duration, cx: &mut Context<Self>) {
        let Some(filter) = self.filter.clone() else { return };
        self.request_id += 1;
        let request_id = self.request_id;
        self.loading = true;
        self.error = None;
        cx.notify();
        let query = self.query.clone();
        let options = self.options;
        self.fetch_task = Some(cx.spawn(async move |this, cx| {
            if !delay.is_zero() {
                cx.background_executor().timer(delay).await;
            }
            let fetched = query.clone();
            let result = cx.background_executor().spawn(async move { fetch_explorer(&query, filter, options, false) }).await;
            this.update(cx, |screen, cx| {
                if screen.request_id != request_id {
                    return;
                }
                screen.loading = false;
                match result {
                    Ok(result) => {
                        let comps = screen.snapshot.as_ref().map(|s| comps_of_boards(&result.boards, &s.comps)).unwrap_or_default();
                        screen.view = Some(Rc::new(ExplorerView { result, comps }));
                        screen.record_recent(&fetched);
                    }
                    Err(err) => screen.error = Some(format!("{err:#}")),
                }
                cx.notify();
            })
            .ok();
        }));
    }
}
