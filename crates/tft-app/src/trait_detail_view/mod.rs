//! The trait detail view shown in the entity modal: description card, stats per breakpoint (a row
//! picks the breakpoint the rest describes), best units and best items on the trait's boards. The
//! meta comps that use the trait are listed under it by the modal (`entity_modal_view`).
//!
//! Text and breakpoint stats come from the snapshot and render at once; units and items load
//! lazily (`tft_core::trait_detail_client`, 1 h disk cache) on a background thread when the view is
//! created, the breakpoint changes or the meta filter changes. Older answers are dropped.

mod breakpoints_card;
mod pair_cards;

use crate::design_tokens::{text_size, tokens};
use crate::entity_hover_card::entity_card_body;
use crate::game_icons::IconKind;
use crate::ui::ui_button::{ButtonSize, ButtonVariant, button_icon, ui_button};
use crate::ui::ui_table_sort::{SortableTables, TableSorts};
use crate::unit_detail_view::widgets::{card, muted};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use std::rc::Rc;
use tft_core::meta_snapshot::{ItemKind, MetaSnapshot};
use tft_core::trait_detail_client::fetch_trait_detail;
use tft_core::trait_detail_raw::TraitDetailRaw;
use tft_core::trait_detail_stats::{TraitDetailData, compute_trait_detail};

const INFO_W: f32 = 300.;
/// Rows of the unit / item cards shown before "Xem thêm", and added by each click.
const PAGE_ROWS: usize = 10;

enum Status {
    Loading,
    Ready,
    Failed(String),
}

pub struct TraitDetailView {
    trait_id: String,
    snapshot: Rc<MetaSnapshot>,
    /// 1-based breakpoint index the units / items describe (`None` = all of them).
    tier: Option<u8>,
    status: Status,
    /// Last answer (kept while a filter change reloads, so the page does not blank out).
    raw: Option<Rc<TraitDetailRaw>>,
    data: Option<Rc<TraitDetailData>>,
    units_shown: usize,
    items_shown: usize,
    /// Column order the user picked per table.
    sorts: TableSorts,
    /// Bumped per request; older answers are ignored.
    generation: u64,
}

impl SortableTables for TraitDetailView {
    fn table_sorts(&self) -> &TableSorts {
        &self.sorts
    }
    fn table_sorts_mut(&mut self) -> &mut TableSorts {
        &mut self.sorts
    }
}

impl TraitDetailView {
    pub fn new(trait_id: &str, snapshot: Rc<MetaSnapshot>, cx: &mut Context<Self>) -> Self {
        let mut view =
            Self { trait_id: trait_id.to_string(), snapshot, tier: None, status: Status::Loading, raw: None, data: None, units_shown: PAGE_ROWS, items_shown: PAGE_ROWS, sorts: TableSorts::default(), generation: 0 };
        view.reload(cx);
        view
    }

    /// New meta: a different filter or patch refetches, otherwise only names / known ids change.
    pub fn set_snapshot(&mut self, snapshot: Rc<MetaSnapshot>, cx: &mut Context<Self>) {
        let refetch = snapshot.filter != self.snapshot.filter || snapshot.patch != self.snapshot.patch;
        self.snapshot = snapshot;
        if refetch {
            self.reload(cx);
        } else {
            self.recompute();
        }
        cx.notify();
    }

    fn recompute(&mut self) {
        let s = &self.snapshot;
        // Components are on nearly every board and say nothing about the trait.
        let wanted_item = |id: &str| s.items.get(id).is_some_and(|i| !matches!(i.kind, ItemKind::Component | ItemKind::Other));
        self.data = self.raw.as_ref().map(|raw| Rc::new(compute_trait_detail(raw, &|id| s.units.contains_key(id), &wanted_item)));
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        self.generation += 1;
        let generation = self.generation;
        self.status = Status::Loading;
        let (id, tier, filter) = (self.trait_id.clone(), self.tier, self.snapshot.filter.clone());
        let tiers = self.snapshot.traits.get(&id).map_or(1, |t| t.breakpoints.len().clamp(1, u8::MAX as usize) as u8);
        let task = cx.background_spawn(async move { fetch_trait_detail(&id, tier, tiers, filter, false) });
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
                        eprintln!("trait detail {}: {err:#}", view.trait_id);
                        view.status = Status::Failed(format!("{err:#}"));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Shows the units / items of one breakpoint (`None` = all). The previous breakpoint's numbers
    /// are cleared at once: they must never be read as the new one's.
    fn select_tier(&mut self, tier: Option<u8>, cx: &mut Context<Self>) {
        if tier == self.tier {
            return;
        }
        self.tier = tier;
        (self.raw, self.data) = (None, None);
        (self.units_shown, self.items_shown) = (PAGE_ROWS, PAGE_ROWS);
        self.reload(cx);
        cx.notify();
    }

    /// "Thử lại": reloads after a failure; ignored while a load is already running.
    fn retry(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.status, Status::Loading) {
            self.reload(cx);
            cx.notify();
        }
    }
}

impl Render for TraitDetailView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let snapshot = self.snapshot.clone();
        let data = self.data.clone();
        let loading = matches!(self.status, Status::Loading);
        let banner = match &self.status {
            Status::Failed(message) => Some(
                v_flex()
                    .gap(px(6.))
                    .items_start()
                    .child(div().text_size(px(text_size::caption())).text_color(tk.danger).child(format!("Không tải được thống kê chi tiết: {message}")))
                    .child(
                        ui_button("trait-detail-retry", ButtonVariant::Secondary, ButtonSize::Sm, false, false, cx)
                            .child(button_icon("refresh", 13.))
                            .child("Thử lại")
                            .on_click(cx.listener(|this, _, _, cx| this.retry(cx))),
                    ),
            ),
            // Older numbers stay on screen while a new filter loads: say they are being replaced.
            Status::Loading if data.is_some() => Some(v_flex().child(muted("Đang cập nhật số liệu theo bộ lọc mới…", cx))),
            _ => None,
        };
        let info = card(cx).w(px(INFO_W)).flex_none().text_size(px(text_size::caption())).children(entity_card_body(&snapshot, IconKind::Trait, &self.trait_id, cx));
        let pairs = h_flex()
            .flex_wrap()
            .items_start()
            .gap(px(12.))
            .child(self.units_card(&snapshot, data.as_deref(), loading, cx))
            .child(self.items_card(&snapshot, data.as_deref(), loading, cx));
        let numbers = v_flex().flex_1().min_w(px(340.)).gap(px(12.)).child(self.breakpoints_card(&snapshot, cx)).child(pairs);
        v_flex().w_full().gap(px(12.)).children(banner).child(h_flex().flex_wrap().items_start().gap(px(12.)).child(info).child(numbers))
    }
}
