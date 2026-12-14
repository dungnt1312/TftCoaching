//! The one item detail view, shaped like MetaTFT's item page (`/items/<id>`). Used identically by
//! the "Trang bị" page (expanded row) and the item modal, so both show the same thing: a header card (recipe, stats,
//! description, avg place / pick rate vs the previous patch), best holders, performance by stage,
//! the holders of the picked stage and the full holder table.
//!
//! The per-item numbers come lazily from MetaTFT's item endpoints (`tft_core::item_detail_client`,
//! 1 h disk cache) on a background thread when the view is created or the meta filter changes;
//! answers of an older request are dropped. Snapshot data (name, recipe, text) renders at once.

mod header_card;
mod holder_cards;
mod stage_cards;

use crate::design_tokens::{text_size, tokens};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, ui_button};
use crate::ui::ui_table_sort::{SortableTables, TableSorts};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use std::rc::Rc;
use tft_core::item_detail_client::fetch_item_detail;
use tft_core::item_detail_raw::ItemDetailRaw;
use tft_core::item_detail_stats::{ItemDetailData, compute_item_detail};
use tft_core::meta_snapshot::MetaSnapshot;

/// Rows of the full holder table shown before "Xem thêm", and added by each click.
const PAGE_ROWS: usize = 15;

enum Status {
    Loading,
    Ready,
    Failed(String),
}

pub struct ItemDetailView {
    item: String,
    snapshot: Rc<MetaSnapshot>,
    status: Status,
    /// Last answer (kept while a filter change reloads, so the page does not blank out).
    raw: Option<Rc<ItemDetailRaw>>,
    data: Option<Rc<ItemDetailData>>,
    /// Stage whose holders the "Cầm ở giai đoạn" card lists.
    stage: u8,
    shown_rows: usize,
    /// Column order the user picked per table.
    sorts: TableSorts,
    /// Bumped per request; older answers are ignored.
    generation: u64,
}

impl SortableTables for ItemDetailView {
    fn table_sorts(&self) -> &TableSorts {
        &self.sorts
    }
    fn table_sorts_mut(&mut self) -> &mut TableSorts {
        &mut self.sorts
    }
}

impl ItemDetailView {
    pub fn new(item: &str, snapshot: Rc<MetaSnapshot>, cx: &mut Context<Self>) -> Self {
        let mut view = Self { item: item.to_string(), snapshot, status: Status::Loading, raw: None, data: None, stage: 2, shown_rows: PAGE_ROWS, sorts: TableSorts::default(), generation: 0 };
        view.reload(cx);
        view
    }

    /// New meta: a different filter or patch refetches, otherwise only names / known units change.
    pub fn set_snapshot(&mut self, snapshot: Rc<MetaSnapshot>, cx: &mut Context<Self>) {
        let refetch = snapshot.filter != self.snapshot.filter || snapshot.patch != self.snapshot.patch;
        self.snapshot = snapshot;
        if refetch {
            self.reload(cx);
        } else {
            self.recompute();
            cx.notify();
        }
    }

    fn recompute(&mut self) {
        let snapshot = &self.snapshot;
        self.data = self.raw.as_ref().map(|raw| Rc::new(compute_item_detail(raw, &|id| snapshot.units.contains_key(id))));
        // Keep the picked stage valid (first stage with data otherwise).
        if let Some(d) = &self.data {
            if !d.stages.iter().any(|s| s.stage == self.stage) {
                self.stage = d.stages.first().map_or(2, |s| s.stage);
            }
        }
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        self.generation += 1;
        let generation = self.generation;
        self.status = Status::Loading;
        let (item, filter) = (self.item.clone(), self.snapshot.filter.clone());
        let task = cx.background_spawn(async move { fetch_item_detail(&item, filter, false) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            this.update(cx, |view, cx| {
                if generation != view.generation {
                    return;
                }
                match result {
                    Ok(raw) => {
                        view.raw = Some(Rc::new(raw));
                        view.status = Status::Ready;
                        view.recompute();
                    }
                    Err(err) => {
                        eprintln!("item detail {}: {err:#}", view.item);
                        view.status = Status::Failed(format!("{err:#}"));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// "Thử lại": reloads after a failure; ignored while a load is already running.
    fn retry(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.status, Status::Loading) {
            self.reload(cx);
            cx.notify();
        }
    }
}

impl Render for ItemDetailView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let snapshot = self.snapshot.clone();
        let data = self.data.clone();
        let loading = matches!(self.status, Status::Loading);
        let banner = match &self.status {
            Status::Failed(message) => Some(
                v_flex().gap(px(6.)).items_start().child(div().text_size(px(text_size::caption())).text_color(tk.danger).child(format!("Không tải được thống kê chi tiết: {message}"))).child(
                    ui_button("item-detail-retry", ButtonVariant::Secondary, ButtonSize::Sm, false, false, cx)
                        .child(crate::ui::ui_button::button_icon("refresh", 13.)).child("Thử lại")
                        .on_click(cx.listener(|this, _, _, cx| this.retry(cx))),
                ),
            ),
            // Older numbers stay on screen while a new filter loads: say they are being replaced.
            Status::Loading if data.is_some() => Some(v_flex().child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child("Đang cập nhật số liệu theo bộ lọc mới…"))),
            _ => None,
        };
        let top = h_flex()
            .flex_wrap()
            .items_start()
            .gap(px(12.))
            .child(self.header_card(&snapshot, data.as_deref(), loading, cx))
            .child(self.best_holders_card(&snapshot, data.as_deref(), loading, cx))
            .child(self.stage_card(data.as_deref(), loading, cx))
            .child(self.stage_holders_card(&snapshot, data.as_deref(), loading, cx));
        v_flex().w_full().gap(px(12.)).children(banner).child(top).child(self.holder_table(&snapshot, data.as_deref(), loading, cx))
    }
}
