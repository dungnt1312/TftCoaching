//! Actions of `PlayerScreen` that change its data: the Riot ID lookup (background fetch), the
//! per-filter aggregates and the rank emblem download that follows a successful lookup.

use super::super::{LookupState, PAGE, PlayerScreen};
use super::player_match_detail_panel::DetailTab;
use gpui_kit::*;
use std::rc::Rc;
use tft_core::player_history_insights::history_insights;
use tft_core::metatft_client::now_ms;
use tft_core::player_profile::{fetch_profile, save_last_search};
use tft_core::player_search_history_store::record_search;
use tft_core::player_profile_insights::{filter_matches, insights};
use tft_core::owner_player::owner_player_region_hint;
use tft_core::profile_icon_cache::{download_profile_icons, download_tacticians, profile_icon_file, tactician_file};
use tft_core::rank_emblem_cache::{EmblemSize, download_emblems, emblem_file, tier_from_rank_text};

impl PlayerScreen {
    /// Starts a lookup of the input's Riot ID on the selected region. `force` = explicit search
    /// (refetch unless fetched < 2 min ago); otherwise a profile cached < 10 min is reused.
    pub(crate) fn search(&mut self, force: bool, cx: &mut Context<Self>) {
        let Some(snapshot) = self.snapshot.clone() else { return };
        let mut riot_id = self.input.read(cx).value().trim().to_string();
        if riot_id.is_empty() {
            // Empty box = "my own account" (Cài đặt › Tài khoản). Not set: the dropdown shows how.
            match owner_player_region_hint() {
                Some((region, owner_id)) => {
                    // No saved / remembered server: keep the one selected in the page.
                    if let Some(region) = region.as_deref().and_then(Self::known_region) {
                        self.region = region;
                    }
                    riot_id = owner_id;
                }
                None => {
                    self.open_history(cx);
                    return;
                }
            }
        }
        // A newer search (e.g. after switching region) supersedes a slow one: `request_id` drops
        // the older response.
        let region = self.region;
        let set_name = snapshot.set_name.clone();
        self.request_id += 1;
        let request_id = self.request_id;
        self.state = LookupState::Loading;
        // Its match list is gone: an open match would be an invisible modal that swallows "back".
        self.expanded = None;
        cx.notify();
        let task = cx.background_spawn(async move {
            fetch_profile(region, &riot_id, &set_name, force)
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            this.update(cx, |screen, cx| {
                if screen.request_id != request_id {
                    return;
                }
                // Only the lookup still current becomes "last search" / top of the history (a
                // superseded slower one must not overwrite it). MetaTFT's spelling of the Riot ID,
                // so later lookups (and follow refreshes) share one cache entry.
                if let Ok(profile) = &result {
                    let (riot_id, rank_text, icon) = (profile.riot_id.clone(), profile.rank_text.clone(), profile.profile_icon_id);
                    cx.background_spawn(async move {
                        if let Err(err) = save_last_search(region, &riot_id) {
                            eprintln!("{err:#}");
                        }
                        if let Err(err) = record_search(region, &riot_id, &rank_text, icon, now_ms()) {
                            eprintln!("{err:#}");
                        }
                    })
                    .detach();
                }
                screen.state = match result {
                    Ok(profile) => LookupState::Result(Rc::new(profile), Rc::default(), Rc::default()),
                    Err(err) => LookupState::Error(format!("{err:#}")),
                };
                screen.expanded = None;
                screen.analyses.clear();
                screen.refresh_insights();
                if let LookupState::Result(profile, ..) = &screen.state {
                    let rank_text = profile.rank_text.clone();
                    let icon = profile.profile_icon_id;
                    let tacticians: Vec<String> = profile.matches.iter().map(|m| m.tactician.clone()).filter(|t| !t.is_empty()).collect();
                    screen.fetch_emblems(&rank_text, cx);
                    screen.fetch_profile_icons(vec![icon], cx);
                    screen.fetch_tacticians(tacticians, cx);
                }
                // Dev aid for off-screen screenshots: `TFT_PLAYER_EXPAND=1` opens the newest match
                // (`=lobby|recap|timeline|round` on that tab).
                if let (Ok(mode), LookupState::Result(profile, ..)) = (std::env::var("TFT_PLAYER_EXPAND"), &screen.state) {
                    if let Some(first) = profile.matches.first().cloned() {
                        screen.detail_tab = match mode.as_str() {
                            "lobby" => DetailTab::Lobby,
                            "recap" => DetailTab::Recap,
                            "timeline" => DetailTab::Timeline,
                            "round" => DetailTab::Round,
                            _ => DetailTab::Analysis,
                        };
                        screen.toggle_match(&first, cx);
                    }
                }
                // Dev aid: `TFT_PLAYER_SHOW_HISTORY=1` opens the search dropdown.
                if std::env::var_os("TFT_PLAYER_SHOW_HISTORY").is_some() {
                    screen.open_history(cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Filter / player changed: recompute the aggregates and restart the history paging.
    pub(crate) fn refresh_insights(&mut self) {
        self.shown = PAGE;
        self.recompute_aggregates();
    }

    /// Recomputes the overview + history aggregates of the current queue + window.
    pub(crate) fn recompute_aggregates(&mut self) {
        self.view_cache.borrow_mut().invalidate();
        let snapshot = self.snapshot.clone();
        if let LookupState::Result(profile, ins, history) = &mut self.state {
            let matches = filter_matches(&profile.matches, self.queue, self.window.limit());
            // Breakpoint counts let single-breakpoint (unique) traits count as played.
            let breakpoints = |id: &str| snapshot.as_ref().and_then(|s| s.traits.get(id)).map(|t| t.breakpoints.len());
            *ins = Rc::new(insights(&matches, &breakpoints));
            if let Some(snapshot) = snapshot.as_deref() {
                *history = Rc::new(history_insights(&matches, snapshot));
            }
        }
    }

    /// Downloads the emblem images of `rank_text`'s tier in the background (once; later lookups
    /// find them on disk) and repaints when they arrive. Until then the placeholder badge shows.
    pub(crate) fn fetch_emblems(&mut self, rank_text: &str, cx: &mut Context<Self>) {
        let Some(tier) = tier_from_rank_text(rank_text) else { return };
        if emblem_file(tier, EmblemSize::Big).is_some() && emblem_file(tier, EmblemSize::Small).is_some() {
            return;
        }
        let task = cx.background_spawn(async move { download_emblems(tier) });
        cx.spawn(async move |this, cx| {
            if task.await > 0 {
                this.update(cx, |_, cx| cx.notify()).ok();
            }
        })
        .detach();
    }

    /// Downloads the match rows' tactician portraits not on disk yet (background; repaints when
    /// any arrived). Until then the row shows the plain level badge.
    pub(crate) fn fetch_tacticians(&mut self, mut uuids: Vec<String>, cx: &mut Context<Self>) {
        uuids.sort_unstable();
        uuids.dedup();
        uuids.retain(|u| tactician_file(u).is_none());
        if uuids.is_empty() {
            return;
        }
        let task = cx.background_spawn(async move { download_tacticians(&uuids) });
        cx.spawn(async move |this, cx| {
            if task.await > 0 {
                this.update(cx, |_, cx| cx.notify()).ok();
            }
        })
        .detach();
    }

    /// Downloads the profile icons of `ids` not on disk yet (profile card, search dropdown) in the
    /// background and repaints when any arrived. Until then a placeholder circle shows.
    pub(crate) fn fetch_profile_icons(&mut self, ids: Vec<u32>, cx: &mut Context<Self>) {
        if ids.iter().all(|&id| id == 0 || profile_icon_file(id).is_some()) {
            return;
        }
        let task = cx.background_spawn(async move { download_profile_icons(&ids) });
        cx.spawn(async move |this, cx| {
            if task.await > 0 {
                this.update(cx, |_, cx| cx.notify()).ok();
            }
        })
        .detach();
    }
}
