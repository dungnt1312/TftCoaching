//! The one champion detail view, shaped like MetaTFT's unit page (`/units/<id>`). It is an entity
//! used identically by the "Tướng" page (expanded row) and the champion modal, so both always show
//! the same thing: left card (portrait, ability / stats tabs, unlock, stats vs previous patch,
//! positioning, star + item-count distribution) and, on the right, recommended builds, best items
//! and a tabbed table (builds, items, positioning, comps, trends).
//!
//! Data: the per-champion numbers come lazily from MetaTFT's own unit endpoints
//! (`tft_core::unit_detail_client`, 1 h disk cache) on a background thread when the view is
//! created or its chips change; answers of an older request are dropped. Everything that the
//! snapshot already has (name, traits, ability, stats, unlock, comps) renders immediately.

mod left_card;
mod left_stats_cards;
mod tabs_panel;
mod tabs_other_panels;
mod top_cards;
pub(crate) mod widgets;

use crate::design_tokens::{text_size, tokens};
use crate::ui::ui_button::{ButtonSize, ButtonVariant, ui_button};
use crate::ui::ui_table_sort::{SortableTables, TableSorts};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use std::rc::Rc;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::unit_detail_client::fetch_unit_detail;
use tft_core::unit_detail_raw::UnitDetailRaw;
use tft_core::unit_detail_stats::{UnitDetailData, UnitDetailQuery, compute_unit_detail};

/// Rows of the builds / items table shown before "Xem thêm", and added by each click.
const PAGE_ROWS: usize = 25;
/// Width of the left card.
const LEFT_W: f32 = 300.;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum DetailTab {
    Builds,
    Items,
    Position,
    Comps,
    Trends,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum AbilityTab {
    Ability,
    Stats,
}

/// Dev aid for screenshots: `TFT_UNIT_DETAIL_TAB=items|position|comps|trends` opens that tab.
fn dev_tab_from_env() -> DetailTab {
    match std::env::var("TFT_UNIT_DETAIL_TAB").as_deref() {
        Ok("items") => DetailTab::Items,
        Ok("position") => DetailTab::Position,
        Ok("comps") => DetailTab::Comps,
        Ok("trends") => DetailTab::Trends,
        _ => DetailTab::Builds,
    }
}

enum Status {
    Loading,
    Ready,
    Failed(String),
}

pub struct UnitDetailView {
    unit: String,
    snapshot: Rc<MetaSnapshot>,
    query: UnitDetailQuery,
    tab: DetailTab,
    ability_tab: AbilityTab,
    status: Status,
    /// Last answer (kept while a chip change reloads, so the page does not blank out).
    raw: Option<Rc<UnitDetailRaw>>,
    data: Option<Rc<UnitDetailData>>,
    shown_rows: usize,
    /// Column order the user picked per table.
    sorts: TableSorts,
    /// Bumped per request; older answers are ignored.
    generation: u64,
}

impl SortableTables for UnitDetailView {
    fn table_sorts(&self) -> &TableSorts {
        &self.sorts
    }
    fn table_sorts_mut(&mut self) -> &mut TableSorts {
        &mut self.sorts
    }
}

impl UnitDetailView {
    pub fn new(unit: &str, snapshot: Rc<MetaSnapshot>, cx: &mut Context<Self>) -> Self {
        let mut view = Self {
            unit: unit.to_string(),
            snapshot,
            query: UnitDetailQuery::default(),
            tab: dev_tab_from_env(),
            ability_tab: AbilityTab::Ability,
            status: Status::Loading,
            raw: None,
            data: None,
            shown_rows: PAGE_ROWS,
            sorts: TableSorts::default(),
            generation: 0,
        };
        view.reload(cx);
        view
    }

    /// New meta: a different rank / days filter or patch refetches, otherwise only names change.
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

    /// Items the game data knows decide which builds are listed.
    fn recompute(&mut self) {
        self.data = self.raw.as_ref().map(|raw| {
            let snapshot = &self.snapshot;
            Rc::new(compute_unit_detail(raw, &self.query, &|id| snapshot.items.contains_key(id)))
        });
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        self.generation += 1;
        let generation = self.generation;
        self.status = Status::Loading;
        let (unit, filter, query) = (self.unit.clone(), self.snapshot.filter.clone(), self.query.clone());
        let task = cx.background_spawn(async move { fetch_unit_detail(&unit, filter, &query, false) });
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
                        eprintln!("unit detail {}: {err:#}", view.unit);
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
        if matches!(self.status, Status::Loading) {
            return;
        }
        self.reload(cx);
        cx.notify();
    }

    fn toggle_star(&mut self, star: u8, cx: &mut Context<Self>) {
        match self.query.stars.iter().position(|s| *s == star) {
            Some(i) => {
                self.query.stars.remove(i);
            }
            None => self.query.stars.push(star),
        }
        self.shown_rows = PAGE_ROWS;
        self.reload(cx);
    }

    fn toggle_artifacts(&mut self, cx: &mut Context<Self>) {
        self.query.artifacts = !self.query.artifacts;
        self.shown_rows = PAGE_ROWS;
        self.reload(cx);
    }
}

impl Render for UnitDetailView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let snapshot = self.snapshot.clone();
        let data = self.data.clone();
        let loading = matches!(self.status, Status::Loading);
        let banner = match &self.status {
            Status::Failed(message) => Some(
                v_flex().gap(px(6.)).items_start().child(div().text_size(px(text_size::caption())).text_color(tk.danger).child(format!("Không tải được thống kê chi tiết: {message}"))).child(
                    ui_button("unit-detail-retry", ButtonVariant::Secondary, ButtonSize::Sm, false, false, cx)
                        .child(crate::ui::ui_button::button_icon("refresh", 13.)).child("Thử lại")
                        .on_click(cx.listener(|this, _, _, cx| this.retry(cx))),
                ),
            ),
            _ => None,
        };
        let right = v_flex()
            .flex_1()
            .min_w(px(520.))
            .gap(px(12.))
            .child(self.top_cards(&snapshot, data.as_deref(), loading, cx))
            .child(self.tabs_panel(&snapshot, data.as_deref(), loading, cx));
        v_flex()
            .w_full()
            .gap(px(8.))
            .children(banner)
            .child(h_flex().flex_wrap().items_start().gap(px(14.)).child(self.left_column(&snapshot, data.as_deref(), cx)).child(right))
    }
}
