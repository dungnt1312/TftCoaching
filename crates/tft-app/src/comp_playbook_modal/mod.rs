//! "Triển khai đội hình": the one comp detail window, opened for every `NavTarget::Comp` (a comps
//! page row, other pages, the pinned window, the palette). Its body is the shared `CompDetailView`
//! (tabs "Triển khai", "Tướng & Trang Bị", ...). `AppRoot` owns one entity for its whole life (per-comp
//! details stay cached) and draws the scrim. The modal also hosts champion / item / trait / augment
//! cards (`entity_modal_view`) with "← Quay lại".

pub(crate) mod hex_board;
mod header;
mod loaders;
mod modal_host;
pub(crate) mod modal_widgets;
mod entity_modal_view;

use gpui_kit::component::scroll::ScrollableElement as _;
use crate::design_tokens::{radius, tokens};
use crate::pinned_comps_state::PinnedComps;
use gpui_kit::component::v_flex;
use gpui_kit::*;
use crate::screens::comps_screen::comps::comp_detail_view::{CompDetailEvent, CompDetailView};
use loaders::DetailLoad;
pub(crate) use modal_host::PlaybookHost;
use std::collections::HashMap;
use std::rc::Rc;
use tft_core::comp_details::CompDetails;
use tft_core::meta_snapshot::MetaSnapshot;

/// Panel width cap and the share of the window it may take.
const PANEL_MAX_W: f32 = 1120.;
const PANEL_W_SHARE: f32 = 0.94;

pub enum PlaybookEvent {
    Close,
    /// "Xem trên trang ...": the owner navigates there (the modal is closed by the page switch).
    OpenOnPage(crate::app_navigation::NavTarget),
}

/// What the modal shows; earlier views are kept for "← Quay lại".
#[derive(Clone, PartialEq)]
pub(crate) enum ModalView {
    Comp(String),
    Entity(crate::game_icons::IconKind, String),
}

impl EventEmitter<PlaybookEvent> for CompPlaybookModal {}

pub struct CompPlaybookModal {
    snapshot: Option<Rc<MetaSnapshot>>,
    /// Open comp (when the comp view is shown).
    comp_id: Option<String>,
    /// Open champion / item / trait / augment (shown instead of the comp).
    entity: Option<(crate::game_icons::IconKind, String)>,
    /// Shared champion detail views (one per champion opened so far; tab state survives "← Quay lại").
    unit_views: HashMap<String, Entity<crate::unit_detail_view::UnitDetailView>>,
    /// Shared item detail views (the very one the "Trang bị" page expands), kept like `unit_views`.
    item_views: HashMap<String, Entity<crate::item_detail_view::ItemDetailView>>,
    /// Trait detail views, kept like `unit_views`.
    trait_views: HashMap<String, Entity<crate::trait_detail_view::TraitDetailView>>,
    /// Views to return to with "← Quay lại" (most recent last).
    back: Vec<ModalView>,
    details: HashMap<String, Rc<CompDetails>>,
    detail_state: HashMap<String, DetailLoad>,
    details_key: String,
    request_id: u64,
    stale_before_request: u64,
    /// The shared comp detail of the open comp and its event subscription.
    comp_view: Option<(Entity<CompDetailView>, Subscription)>,
    focus: FocusHandle,
    /// What had the keyboard focus before the modal opened.
    prev_focus: Option<FocusHandle>,
    _pin_changes: Subscription,
}

impl CompPlaybookModal {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            snapshot: None,
            comp_id: None,
            entity: None,
            unit_views: HashMap::new(),
            item_views: HashMap::new(),
            trait_views: HashMap::new(),
            back: Vec::new(),
            details: HashMap::new(),
            detail_state: HashMap::new(),
            details_key: String::new(),
            request_id: 0,
            stale_before_request: 0,
            comp_view: None,
            focus: cx.focus_handle(),
            prev_focus: None,
            // "Ghim" in the header reflects the shared pinned list.
            _pin_changes: cx.observe_global::<PinnedComps>(|_, cx| cx.notify()),
        }
    }

    pub fn is_open(&self) -> bool {
        self.current().is_some()
    }

    fn current(&self) -> Option<ModalView> {
        match (&self.entity, &self.comp_id) {
            (Some((kind, id)), _) => Some(ModalView::Entity(*kind, id.clone())),
            (None, Some(id)) => Some(ModalView::Comp(id.clone())),
            (None, None) => None,
        }
    }

    /// Before switching views: remember focus on first open, push the current view for "back".
    fn before_switch(&mut self, next: &ModalView, window: &mut Window, cx: &mut Context<Self>) {
        match self.current() {
            None => {
                self.prev_focus = window.focused(cx);
                self.back.clear();
            }
            Some(cur) if &cur != next => self.back.push(cur),
            Some(_) => {}
        }
    }

    /// Shows a champion / item / trait / augment card (over the current view, which "back" returns to).
    pub fn open_entity(&mut self, kind: crate::game_icons::IconKind, id: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.snapshot.is_none() || id.is_empty() {
            return false;
        }
        self.before_switch(&ModalView::Entity(kind, id.to_string()), window, cx);
        self.entity = Some((kind, id.to_string()));
        self.sync_detail_views(cx);
        window.focus(&self.focus, cx);
        cx.notify();
        true
    }

    /// "← Quay lại": the previous view; false when there is none.
    pub fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(view) = self.back.pop() else { return false };
        match view {
            ModalView::Entity(kind, id) => self.entity = Some((kind, id)),
            ModalView::Comp(id) => {
                self.entity = None;
                self.comp_id = Some(id);
                self.ensure_details(cx);
            }
        }
        self.sync_detail_views(cx);
        window.focus(&self.focus, cx);
        cx.notify();
        true
    }

    pub fn can_go_back(&self) -> bool {
        !self.back.is_empty()
    }

    /// Shows `id` (replacing the current view when already open). False when the comp is unknown.
    pub fn open(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.snapshot.as_ref().is_some_and(|s| s.comps.iter().any(|c| c.id == id)) {
            return false;
        }
        self.before_switch(&ModalView::Comp(id.to_string()), window, cx);
        self.entity = None;
        self.comp_id = Some(id.to_string());
        self.ensure_details(cx);
        window.focus(&self.focus, cx);
        cx.notify();
        true
    }

    /// Hides the modal; returns the handle that had the focus before it opened.
    pub fn close(&mut self, cx: &mut Context<Self>) -> Option<FocusHandle> {
        self.comp_id = None;
        self.entity = None;
        self.back.clear();
        // Nothing is on screen: drop the champion views (they are rebuilt from the 1 h disk cache).
        self.unit_views.clear();
        self.item_views.clear();
        self.trait_views.clear();
        self.comp_view = None;
        cx.notify();
        self.prev_focus.take()
    }

    /// New meta: details of another set / patch / queue are dropped. True when the open comp is gone
    /// (the caller closes the modal).
    pub fn set_snapshot(&mut self, snapshot: Rc<MetaSnapshot>, cx: &mut Context<Self>) -> bool {
        // The queue is part of the key: comp ids are cluster numbers of one queue's clustering, so
        // the same id may be another comp in Ranked and in Double Up.
        let key = format!("{}|{}|{}", snapshot.set_name, snapshot.patch, snapshot.filter.queue.id());
        if key != self.details_key {
            self.details.clear();
            self.detail_state.clear();
            self.stale_before_request = self.request_id;
            self.details_key = key;
        }
        // Only the comp view can vanish with a new meta (entity cards render from whatever exists).
        let gone = self.entity.is_none() && self.comp_id.as_ref().is_some_and(|id| !snapshot.comps.iter().any(|c| &c.id == id));
        // Only the champion view on screen follows the new meta (a refetch per hidden view would be
        // wasted requests); the others are dropped and rebuilt when "← Quay lại" reaches them.
        let shown = |kind| match &self.entity {
            Some((k, id)) if *k == kind => Some(id.clone()),
            _ => None,
        };
        use crate::game_icons::IconKind;
        let (shown_unit, shown_item, shown_trait) = (shown(IconKind::Champion), shown(IconKind::Item), shown(IconKind::Trait));
        self.unit_views.retain(|id, _| shown_unit.as_ref() == Some(id));
        for view in self.unit_views.values() {
            view.update(cx, |view, cx| view.set_snapshot(snapshot.clone(), cx));
        }
        self.item_views.retain(|id, _| shown_item.as_ref() == Some(id));
        for view in self.item_views.values() {
            view.update(cx, |view, cx| view.set_snapshot(snapshot.clone(), cx));
        }
        self.trait_views.retain(|id, _| shown_trait.as_ref() == Some(id));
        for view in self.trait_views.values() {
            view.update(cx, |view, cx| view.set_snapshot(snapshot.clone(), cx));
        }
        if let Some((view, _)) = &self.comp_view {
            let snapshot = snapshot.clone();
            view.update(cx, |view, cx| view.set_snapshot(snapshot, cx));
        }
        self.snapshot = Some(snapshot);
        if !gone && self.is_open() {
            self.ensure_details(cx);
        }
        cx.notify();
        gone
    }

    /// Keeps a champion / item / trait view only for the shown entity and those on the back stack, and
    /// creates the shown one when missing (a view fetches when created, so hidden ones never do).
    fn sync_detail_views(&mut self, cx: &mut Context<Self>) {
        use crate::game_icons::IconKind::{Champion, Item, Trait};
        let keep = |kind| {
            let mut ids: Vec<String> = self.back.iter().filter_map(|v| match v {
                ModalView::Entity(k, id) if *k == kind => Some(id.clone()),
                _ => None,
            }).collect();
            if let Some((k, id)) = &self.entity {
                if *k == kind {
                    ids.push(id.clone());
                }
            }
            ids
        };
        let (keep_units, keep_items, keep_traits) = (keep(Champion), keep(Item), keep(Trait));
        self.unit_views.retain(|id, _| keep_units.contains(id));
        self.item_views.retain(|id, _| keep_items.contains(id));
        self.trait_views.retain(|id, _| keep_traits.contains(id));
        match (self.entity.clone(), self.snapshot.clone()) {
            (Some((Champion, id)), Some(snapshot)) => {
                self.unit_views.entry(id.clone()).or_insert_with(|| cx.new(|cx| crate::unit_detail_view::UnitDetailView::new(&id, snapshot, cx)));
            }
            (Some((Item, id)), Some(snapshot)) => {
                self.item_views.entry(id.clone()).or_insert_with(|| cx.new(|cx| crate::item_detail_view::ItemDetailView::new(&id, snapshot, cx)));
            }
            (Some((Trait, id)), Some(snapshot)) => {
                self.trait_views.entry(id.clone()).or_insert_with(|| cx.new(|cx| crate::trait_detail_view::TraitDetailView::new(&id, snapshot, cx)));
            }
            _ => {}
        }
    }

    /// Alt+1..5 while the window shows a comp: switch its detail tab.
    pub fn select_detail_tab(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.entity.is_none() {
            if let Some(view) = self.sync_comp_view(cx) {
                view.update(cx, |view, cx| view.select_tab(index, cx));
            }
        }
    }

    /// The shared detail view for the open comp, created when the comp changes and fed the
    /// detail / error this modal loads (cheap when nothing changed).
    fn sync_comp_view(&mut self, cx: &mut Context<Self>) -> Option<Entity<CompDetailView>> {
        let (Some(snapshot), Some(id)) = (self.snapshot.clone(), self.comp_id.clone()) else {
            self.comp_view = None;
            return None;
        };
        let details = self.details.get(&id).cloned();
        let error = match self.detail_state.get(&id) {
            Some(DetailLoad::Failed(message)) => Some(message.clone()),
            _ => None,
        };
        let current = self.comp_view.as_ref().filter(|(view, _)| view.read(cx).comp_id() == id).map(|(view, _)| view.clone());
        let view = match current {
            Some(view) => view,
            None => {
                let view = cx.new(|cx| CompDetailView::new(snapshot, &id, details.clone(), cx));
                let sub = cx.subscribe(&view, |this, _, event: &CompDetailEvent, cx| match event {
                    CompDetailEvent::Retry(id) => {
                        this.detail_state.remove(id);
                        this.load_details(id.clone(), cx);
                    }
                    // A counter comp: show it here (the current one goes on the back stack).
                    CompDetailEvent::OpenComp(id) => crate::app_navigation::navigate(crate::app_navigation::NavTarget::Comp(id.clone()), cx),
                });
                self.comp_view = Some((view.clone(), sub));
                view
            }
        };
        view.update(cx, |view, cx| view.set_details(details, error, cx));
        Some(view)
    }
}

impl Render for CompPlaybookModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let panel_w = (f32::from(window.viewport_size().width) * PANEL_W_SHARE).min(PANEL_MAX_W);
        if let (Some(snapshot), Some((kind, entity_id))) = (self.snapshot.clone(), self.entity.clone()) {
            return self.render_entity(&snapshot, kind, &entity_id, panel_w, cx).into_any_element();
        }
        let (Some(snapshot), Some(id)) = (self.snapshot.clone(), self.comp_id.clone()) else { return div().into_any_element() };
        let Some(comp) = snapshot.comps.iter().find(|c| c.id == id) else { return div().into_any_element() };
        let view = self.sync_comp_view(cx);
        let body = v_flex()
            // One scroll container per comp, so switching comps starts at the top.
            .id(SharedString::from(format!("playbook-body-{id}")))
            .flex_1()
            .min_h_0()
            .overflow_y_scrollbar()
            .px(px(20.))
            .py(px(14.))
            .children(view);
        v_flex()
            .id("playbook-panel")
            .track_focus(&self.focus)
            .w(px(panel_w))
            .h(relative(0.92))
            .overflow_hidden()
            .rounded(px(radius::LG))
            .border_1()
            .border_color(tk.border_strong)
            .bg(tk.surface_raised)
            .text_color(tk.text)
            .shadow_lg()
            // A press inside the panel must not count as a scrim click when released outside.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            // Clicks inside the panel must not reach the scrim (which closes the modal).
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(self.render_header(&snapshot, comp, cx))
            .child(body)
            .into_any_element()
    }
}
