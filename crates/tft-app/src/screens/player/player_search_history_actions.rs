//! State + actions of the search box dropdown (history / followed / live suggestions) of the
//! Player page: open / close, typing, keyboard selection, picking and removing entries.
//! Rendering is in `player_search_history_dropdown.rs`, the entry list in
//! `player_search_history_entries.rs`.

use super::super::{PlayerScreen, REGIONS};
use super::player_search_history_entries::{DropdownEntry, EntryKind, SuggestState, build_entries, move_selection, suggest_cache_key, suggest_query};
use gpui_kit::component::input::InputEvent;
use gpui_kit::*;
use std::collections::HashSet;
use std::time::Duration;
use tft_core::followed_players_store::FollowedPlayer;
use tft_core::owner_player::owner_player;
use tft_core::player_search::{PlayerHit, search_players};
use tft_core::player_search_history_store::{SearchHistoryEntry, load_history, remove_entry, update_history};

/// Pause after the last keystroke before a live name search is sent.
const SUGGEST_DEBOUNCE: Duration = Duration::from_millis(400);
/// Grace period after the input loses focus, so a click on the dropdown lands first.
const BLUR_GRACE: Duration = Duration::from_millis(150);
/// Rows looked up per dropdown opening when their rank / icon is unknown.
const BACKFILL_MAX: usize = 6;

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
    /// (region, Riot ID) of the account set in Cài đặt › Tài khoản, re-read on every opening.
    pub owner: Option<(String, String)>,
    /// The region picker (left of the box) is open.
    pub region_menu_open: bool,
    /// Rank + icon looked up for rows saved without them (owner, followed, older history).
    pub known: Vec<SearchHistoryEntry>,
    /// Riot IDs already looked up this run (found or not), so they are asked once.
    pub backfilled: HashSet<String>,
}

impl PlayerScreen {
    /// Rows of the dropdown for the text typed so far.
    pub(crate) fn dropdown_entries(&self, cx: &App) -> Vec<DropdownEntry> {
        let typed = self.input.read(cx).value().to_string();
        build_entries(self.history.owner.as_ref(), &self.history.recent, &self.history.known, &self.follow.list, &self.history.hits, &typed)
    }

    pub(crate) fn on_search_input_event(&mut self, event: &InputEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            InputEvent::PressEnter { .. } => {
                self.history.open = false;
                self.search(true, cx);
            }
            InputEvent::Focus => self.open_history(cx),
            InputEvent::Change => self.on_typed(window, cx),
            // Dev aid `TFT_PLAYER_SHOW_HISTORY`: an off-screen capture window never keeps focus,
            // so its blur must not close the dropdown being captured.
            InputEvent::Blur if std::env::var_os("TFT_PLAYER_SHOW_HISTORY").is_some() => {}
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
        self.history.owner = owner_player();
        self.history.open = true;
        let icons: Vec<u32> = self.history.recent.iter().map(|e| e.profile_icon_id).collect();
        self.fetch_profile_icons(icons, cx);
        self.backfill_ranks(cx);
        self.history.selected = None;
        cx.notify();
    }

    /// Rows without a rank / icon (owner, followed, history saved before ranks were kept): looks a
    /// few of them up by name on MetaTFT in the background (cached 10 min), keeps the result in
    /// `known` and in the saved history, then repaints. Each Riot ID is asked once per run.
    fn backfill_ranks(&mut self, cx: &mut Context<Self>) {
        let rows = build_entries(self.history.owner.as_ref(), &self.history.recent, &self.history.known, &self.follow.list, &[], "");
        let wanted: Vec<(String, String)> = rows
            .into_iter()
            .filter(|e| e.rank_text.is_empty() && e.icon_id == 0)
            .filter(|e| self.history.backfilled.insert(FollowedPlayer::new(&e.region, &e.riot_id).key()))
            .take(BACKFILL_MAX)
            .map(|e| (e.region, e.riot_id))
            .collect();
        if wanted.is_empty() {
            return;
        }
        let task = cx.background_spawn(async move {
            wanted
                .into_iter()
                .filter_map(|(region, riot_id)| {
                    let name = riot_id.rsplit_once('#').map_or(riot_id.as_str(), |(n, _)| n).to_string();
                    let hits = search_players(&name).ok()?;
                    let hit = hits.into_iter().find(|h| FollowedPlayer::new(&h.region, &h.riot_id).same_as(&region, &riot_id))?;
                    Some(SearchHistoryEntry { region, riot_id, last_viewed_ms: 0, rank_text: hit.rating, profile_icon_id: hit.profile_icon_id })
                })
                .collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let found = task.await;
            if found.is_empty() {
                return;
            }
            this.update(cx, |screen, cx| {
                // Saved history rows keep the rank + icon for the next openings.
                let mut changed = false;
                let saved = update_history(|saved| {
                    for f in &found {
                        for e in saved.iter_mut().filter(|e| FollowedPlayer::new(&e.region, &e.riot_id).same_as(&f.region, &f.riot_id)) {
                            e.rank_text = f.rank_text.clone();
                            e.profile_icon_id = f.profile_icon_id;
                            changed = true;
                        }
                    }
                });
                match saved {
                    Ok(saved) if changed => screen.history.recent = saved,
                    Ok(_) => {}
                    Err(err) => eprintln!("{err:#}"),
                }
                screen.fetch_profile_icons(found.iter().map(|f| f.profile_icon_id).collect(), cx);
                screen.history.known.extend(found);
                cx.notify();
            })
            .ok();
        })
        .detach();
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
        let key = suggest_cache_key(&name);
        if let Some(cached) = self.history.suggest.cache.get(&key) {
            self.history.hits = cached.clone();
            self.fetch_suggestion_icons(cx);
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
                        screen.fetch_suggestion_icons(cx);
                    }
                    Err(err) => eprintln!("gợi ý người chơi: {err:#}"),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Downloads the pictures of the suggestion rows actually listed (not of every hit: only a few
    /// are shown, and each download is a sequential request).
    fn fetch_suggestion_icons(&mut self, cx: &mut Context<Self>) {
        let ids: Vec<u32> = self.dropdown_entries(cx).into_iter().filter(|e| e.kind == EntryKind::Suggestion).map(|e| e.icon_id).collect();
        self.fetch_profile_icons(ids, cx);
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
        if self.history.recent.iter().any(|e| FollowedPlayer::new(&e.region, &e.riot_id).same_as(region, riot_id)) {
            self.persist_history(cx, |list| {
                remove_entry(list, region, riot_id);
            });
        }
    }

    pub(crate) fn clear_history(&mut self, cx: &mut Context<Self>) {
        self.persist_history(cx, Vec::clear);
    }

    /// Applies `change` to the saved history (locked read-modify-write, atomic file) and shows the result.
    fn persist_history(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Vec<SearchHistoryEntry>)) {
        match update_history(change) {
            Ok(list) => self.history.recent = list,
            Err(err) => eprintln!("{err:#}"),
        }
        self.history.selected = None;
        cx.notify();
    }

    /// `REGIONS` spelling of a platform ("vn2" → "VN2").
    pub(crate) fn known_region(platform: &str) -> Option<&'static str> {
        REGIONS.iter().copied().find(|r| r.eq_ignore_ascii_case(platform))
    }
}
