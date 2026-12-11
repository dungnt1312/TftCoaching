//! State + actions of the search box dropdown (history / followed / live suggestions) of the
//! Player page: open / close, typing, keyboard selection, picking and removing entries.
//! Rendering is in `player_search_history_dropdown.rs`, the entry list in
//! `player_search_history_entries.rs`.

use super::super::{PlayerScreen, REGIONS};
use super::player_search_history_entries::{DropdownEntry, SuggestState, build_entries, move_selection, suggest_query};
use gpui_kit::component::input::InputEvent;
use gpui_kit::*;
use std::time::Duration;
use tft_core::metatft_client::now_ms;
use tft_core::player_search::{PlayerHit, search_players};
use tft_core::player_search_history_store::{SearchHistoryEntry, load_history, remove_entry, save_history};
use tft_core::text_search::normalize;

/// Pause after the last keystroke before a live name search is sent.
const SUGGEST_DEBOUNCE: Duration = Duration::from_millis(400);
/// Grace period after the input loses focus, so a click on the dropdown lands first.
const BLUR_GRACE: Duration = Duration::from_millis(150);

#[derive(Default)]
pub(crate) struct HistoryDropdown {
    pub open: bool,
    pub selected: Option<usize>,
    pub recent: Vec<SearchHistoryEntry>,
    /// Live hits of the currently typed name.
    pub hits: Vec<PlayerHit>,
    pub suggest: SuggestState,
    /// The mouse is over the dropdown (a press there is not a "click outside").
    pub over_popup: bool,
    /// Value just set by code (picking an entry): its `Change` must not reopen the dropdown.
    pub quiet_value: Option<String>,
}

impl PlayerScreen {
    /// Rows of the dropdown for the text typed so far.
    pub(crate) fn dropdown_entries(&self, cx: &App) -> Vec<DropdownEntry> {
        let typed = self.input.read(cx).value().to_string();
        build_entries(&self.history.recent, &self.follow.list, &self.history.hits, &typed, now_ms())
    }

    pub(crate) fn on_search_input_event(&mut self, event: &InputEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            InputEvent::PressEnter { .. } => {
                self.history.open = false;
                self.search(true, cx);
            }
            InputEvent::Focus => self.open_history(cx),
            InputEvent::Change => self.on_typed(window, cx),
            InputEvent::Blur => {
                cx.spawn_in(window, async move |this, cx| {
                    cx.background_executor().timer(BLUR_GRACE).await;
                    this.update_in(cx, |screen, window, cx| {
                        if !screen.history.over_popup && !screen.input.read(cx).focus_handle(cx).is_focused(window) {
                            screen.close_history(cx);
                        }
                    })
                    .ok();
                })
                .detach();
            }
        }
    }

    pub(crate) fn open_history(&mut self, cx: &mut Context<Self>) {
        self.history.recent = load_history();
        self.history.open = true;
        self.history.selected = None;
        cx.notify();
    }

    pub(crate) fn close_history(&mut self, cx: &mut Context<Self>) {
        if self.history.open {
            self.history.open = false;
            self.history.selected = None;
            cx.notify();
        }
    }

    fn on_typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let value = self.input.read(cx).value().to_string();
        if self.history.quiet_value.take().is_some_and(|quiet| quiet == value) || !self.input.read(cx).focus_handle(cx).is_focused(window) {
            return;
        }
        if !self.history.open {
            self.open_history(cx);
        }
        self.history.selected = None;
        self.update_suggestions(&value, cx);
        cx.notify();
    }

    /// Live name suggestions of the typed text: cached, else fetched (debounced, off-thread).
    fn update_suggestions(&mut self, typed: &str, cx: &mut Context<Self>) {
        self.history.suggest.seq += 1;
        let seq = self.history.suggest.seq;
        let Some(name) = suggest_query(typed) else {
            self.history.hits.clear();
            return;
        };
        let key = normalize(&name);
        if let Some(cached) = self.history.suggest.cache.get(&key) {
            self.history.hits = cached.clone();
            return;
        }
        self.history.hits.clear();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SUGGEST_DEBOUNCE).await;
            if !this.update(cx, |screen, _| screen.history.suggest.seq == seq).unwrap_or(false) {
                return;
            }
            let lookup = name.clone();
            let result = cx.background_executor().spawn(async move { search_players(&lookup) }).await;
            this.update(cx, |screen, cx| {
                match result {
                    Ok(hits) => {
                        if screen.history.suggest.seq == seq {
                            screen.history.hits = hits.clone();
                        }
                        screen.history.suggest.cache.insert(key, hits);
                    }
                    Err(err) => eprintln!("gợi ý người chơi: {err:#}"),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// ↑ / ↓ in the dropdown (↓ opens it when closed). Returns whether the key was consumed.
    pub(crate) fn move_history_selection(&mut self, delta: i32, cx: &mut Context<Self>) -> bool {
        if !self.history.open {
            if delta < 0 {
                return false;
            }
            self.open_history(cx);
        }
        let entries = self.dropdown_entries(cx);
        if entries.is_empty() {
            return false;
        }
        self.history.selected = move_selection(self.history.selected, delta, entries.len());
        cx.notify();
        true
    }

    /// Enter on the highlighted row. Returns whether a row was picked.
    pub(crate) fn pick_selected_history(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let entry = self.history.selected.filter(|_| self.history.open).and_then(|i| self.dropdown_entries(cx).into_iter().nth(i));
        match entry {
            Some(e) => {
                self.open_player(&e.riot_id, &e.region, window, cx);
                true
            }
            None => false,
        }
    }

    pub(crate) fn remove_history_entry(&mut self, region: &str, riot_id: &str, cx: &mut Context<Self>) {
        if remove_entry(&mut self.history.recent, region, riot_id) {
            self.persist_history(cx);
        }
    }

    pub(crate) fn clear_history(&mut self, cx: &mut Context<Self>) {
        self.history.recent.clear();
        self.persist_history(cx);
    }

    fn persist_history(&mut self, cx: &mut Context<Self>) {
        if let Err(err) = save_history(&self.history.recent) {
            eprintln!("{err:#}");
        }
        self.history.selected = None;
        cx.notify();
    }

    /// `REGIONS` spelling of a platform ("vn2" → "VN2").
    pub(crate) fn known_region(platform: &str) -> Option<&'static str> {
        REGIONS.iter().copied().find(|r| r.eq_ignore_ascii_case(platform))
    }
}
