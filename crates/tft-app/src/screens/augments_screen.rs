//! "Lõi" page, laid out like MetaTFT's augment tier list: one row per tier (S, A, B… in
//! MetaTFT's own colours) or per rarity ("Theo nâng cấp"), icons tinted silver / gold / prismatic
//! like MetaTFT (`tft_core::augment_icon_tint`, built once in the background), a name search,
//! rarity badges and a detail modal. Reference material for use out of game only; no augment
//! win rates or placements anywhere. Views live in `screens/augments/*`.

use crate::comp_view_parts::new_search_input;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::*;
use std::collections::HashMap;
use std::rc::Rc;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::text_search::{SearchKey, normalize};

#[path = "augments/mod.rs"]
mod augments;

/// Rarity values in display order with their Vietnamese labels.
pub(crate) const RARITIES: [(&str, &str); 3] = [("Silver", "Bạc"), ("Gold", "Vàng"), ("Prismatic", "Kim Cương")];

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum AugmentSort {
    /// One row per MetaTFT tier (S, A, …), silver → gold → prismatic inside a row.
    ByTier,
    /// One row per rarity, best tier first inside a row.
    ByRarity,
}

/// One displayed row after sorting + filtering.
pub(crate) struct AugmentRow {
    pub label: String,
    pub color: Hsla,
    pub ids: Vec<String>,
}

pub struct AugmentsScreen {
    pub(crate) snapshot: Option<Rc<MetaSnapshot>>,
    pub(crate) search: Entity<InputState>,
    query: String,
    pub(crate) rarity: Option<&'static str>,
    pub(crate) sort: AugmentSort,
    pub(crate) selected: Option<String>,
    pub(crate) rows: Vec<AugmentRow>,
    keys: HashMap<String, SearchKey>,
    pub(crate) list_scroll: ScrollHandle,
    /// Width of the page body, measured each paint: narrow pages stack the detail above the rows.
    pub(crate) page_width: Rc<std::cell::Cell<f32>>,
    /// Set by `focus_augment` (no window there): the search box is emptied on the next render.
    pub(crate) clear_search: bool,
    /// Focused while the detail modal is open, so Esc reaches this page wherever focus was.
    pub(crate) modal_focus: FocusHandle,
    /// The augment `modal_focus` was last given the keyboard for (once per opening).
    pub(crate) modal_focused_for: Option<String>,
    _subscription: Subscription,
}

impl AugmentsScreen {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = new_search_input("Tìm lõi...", window, cx);
        let subscription = cx.subscribe(&search, |this, search, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                this.query = normalize(&search.read(cx).value());
                this.refresh();
                cx.notify();
            }
        });
        Self {
            snapshot: None,
            search,
            query: String::new(),
            rarity: None,
            sort: AugmentSort::ByTier,
            selected: None,
            rows: Vec::new(),
            keys: HashMap::new(),
            list_scroll: ScrollHandle::new(),
            page_width: Rc::new(std::cell::Cell::new(0.)),
            clear_search: false,
            modal_focus: cx.focus_handle(),
            modal_focused_for: None,
            _subscription: subscription,
        }
    }

    pub fn set_snapshot(&mut self, snapshot: Rc<MetaSnapshot>, cx: &mut Context<Self>) {
        self.keys = snapshot.augments.iter().map(|(id, a)| (id.clone(), SearchKey::new([a.name.as_str()]))).collect();
        self.snapshot = Some(snapshot.clone());
        self.refresh();
        // Dev aid for screenshots: `TFT_AUGMENT=<part of a name>` pre-selects that augment.
        if let (None, Ok(q)) = (&self.selected, std::env::var("TFT_AUGMENT")) {
            let q = normalize(&q);
            self.selected = snapshot.augments.iter().find(|(_, a)| normalize(&a.name).contains(&q)).map(|(id, _)| id.clone());
        }
        cx.notify();
    }

    fn passes(&self, s: &MetaSnapshot, id: &str) -> bool {
        let Some(info) = s.augments.get(id) else { return self.rarity.is_none() && self.query.is_empty() };
        self.rarity.is_none_or(|r| info.rarity == r) && self.keys.get(id).is_none_or(|k| k.matches(&self.query))
    }

    /// Rebuilds the displayed rows from the snapshot, sort, search and rarity filter.
    pub(crate) fn refresh(&mut self) {
        let Some(s) = self.snapshot.clone() else { return };
        let rarity_rank = |id: &str| s.augments.get(id).and_then(|a| RARITIES.iter().position(|(r, _)| *r == a.rarity)).unwrap_or(RARITIES.len());
        self.rows = match self.sort {
            AugmentSort::ByTier => s
                .augment_tiers
                .iter()
                .map(|tier| {
                    let mut ids: Vec<String> = tier.augments.iter().filter(|id| self.passes(&s, id)).cloned().collect();
                    ids.sort_by_key(|id| rarity_rank(id));
                    AugmentRow { label: tier.label.clone(), color: augments::augment_tier_grid::parse_hex(&tier.color), ids }
                })
                .collect(),
            AugmentSort::ByRarity => RARITIES
                .iter()
                .map(|(rarity, label)| AugmentRow {
                    label: label.to_string(),
                    color: augments::augment_tier_grid::rarity_color(rarity),
                    ids: s.augment_tiers.iter().flat_map(|t| t.augments.iter()).filter(|id| s.augments.get(*id).is_some_and(|a| a.rarity == *rarity) && self.passes(&s, id)).cloned().collect(),
                })
                .collect(),
        };
        self.rows.retain(|row| !row.ids.is_empty());
    }

    /// Cross-link / palette target: show this augment (select it, clear filters hiding it, scroll to it).
    pub fn focus_augment(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(snapshot) = self.snapshot.clone() else { return };
        let Some(info) = snapshot.augments.get(id) else { return };
        self.query.clear();
        self.clear_search = true;
        if self.rarity.is_some_and(|r| r != info.rarity) {
            self.rarity = None;
        }
        self.selected = Some(id.to_string());
        self.refresh();
        if let Some(pos) = self.rows.iter().position(|r| r.ids.iter().any(|a| a == id)) {
            self.list_scroll.scroll_to_top_of_item(pos);
        }
        cx.notify();
    }

    /// Called when the page is opened: focus + select-all the search box.
    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let handle = self.search.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        self.search.update(cx, |input, cx| input.select_all(window, cx));
    }
}
