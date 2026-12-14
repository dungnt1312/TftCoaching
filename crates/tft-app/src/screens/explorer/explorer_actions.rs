//! `ExplorerScreen` state changes: editing the query and the debounced, off-thread fetch.
//! A newer request supersedes an older one: replacing `fetch_task` cancels a pending debounce
//! timer and `request_id` drops the response of a request already on the wire.

use super::super::ExplorerScreen;
use super::ExplorerView;
use super::explorer_filter_search::Pick;
use super::explorer_tabs::ExplorerTab;
use gpui_kit::*;
use std::rc::Rc;
use std::time::Duration;
use tft_core::metatft_explorer_client::fetch_explorer;
use tft_core::metatft_explorer_query::{ExplorerQuery, UnitCond};
use tft_core::metatft_explorer_result::comps_of_boards;

/// Clicks within this window collapse into one request.
const DEBOUNCE: Duration = Duration::from_millis(350);

/// A condition of the query (one card).
#[derive(Clone, Copy, Debug)]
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

    /// Opens a result tab. A split tab (+1 / server / rank / level) is fetched when first shown; the
    /// other tables come back from the disk cache.
    pub(crate) fn set_tab(&mut self, tab: ExplorerTab, cx: &mut Context<Self>) {
        self.tab = tab;
        self.reset_table_search();
        self.table_changed(cx);
        if let Some(split) = tab.split().filter(|split| *split != self.options.split) {
            self.options.split = split;
            self.fetch(Duration::ZERO, cx);
        }
    }

    /// The row a table search found leaves the table once it is added to the query, and other tabs
    /// list other things: a kept search text would only show an empty table.
    fn reset_table_search(&mut self) {
        self.table_query.clear();
        self.clear_table_search = true;
    }

    /// The listed rows changed (tab, tool row filter): start from the first page of rows again.
    pub(crate) fn table_changed(&mut self, cx: &mut Context<Self>) {
        self.shown_rows = self.tab.page_rows();
        cx.notify();
    }

    pub(crate) fn toggle_cost(&mut self, cost: u8, cx: &mut Context<Self>) {
        match self.costs.iter().position(|c| *c == cost) {
            Some(i) => drop(self.costs.remove(i)),
            None => self.costs.push(cost),
        }
        self.table_changed(cx);
    }

    pub(crate) fn set_search_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.filter_search.open != open {
            self.filter_search.open = open;
            cx.notify();
        }
    }

    /// A row of the filter search was chosen (click or Enter): add it and empty the box.
    pub(crate) fn pick(&mut self, pick: Pick, window: &mut Window, cx: &mut Context<Self>) {
        match pick {
            Pick::Unit(unit) => self.query.merge_unit(unit),
            Pick::Item(item) if item.excluded => self.query.put_item(item),
            Pick::Item(item) => self.query.add_item(&item.item, item.on_unit.as_deref()),
            Pick::Trait(t) => self.query.put_trait(t),
            Pick::Level(level) => self.query.level = Some(level),
        }
        self.filter_search.query.clear();
        self.search.update(cx, |input, cx| input.set_value("", window, cx));
        self.query_changed(cx);
    }

    /// Moves an item condition to another holder (None = anyone). The same item already wanted there
    /// is replaced rather than listed twice.
    pub(crate) fn set_item_holder(&mut self, index: usize, holder: Option<String>) {
        if index < self.query.items.len() {
            let mut item = self.query.items.remove(index);
            item.on_unit = holder;
            self.query.items.retain(|c| !(c.item == item.item && c.on_unit == item.on_unit));
            let at = index.min(self.query.items.len());
            self.query.items.insert(at, item);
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

    /// "Có" ↔ "Không có" of one card.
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

    pub(crate) fn query_changed(&mut self, cx: &mut Context<Self>) {
        self.filter_search.open = false;
        self.bookmarks_open = false;
        self.reset_table_search();
        self.shown_rows = self.tab.page_rows();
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
