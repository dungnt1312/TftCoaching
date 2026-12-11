//! The app owner's own match history: the Riot ID set in "Cài đặt AI" (`tft_core::owner_player`),
//! never the player last searched on the Người chơi page. Shared app-wide so every comp detail (side
//! "Triển khai" modal) shows "Lịch sử của anh" from one load. `fetch_profile` keeps its own
//! 10-minute disk cache; this keeps the parsed matches in memory for `TTL` and drops them when the
//! season or the configured Riot ID changes.

use gpui_kit::*;
use std::rc::Rc;
use std::time::{Duration, Instant};
use tft_core::owner_player::owner_player;
use tft_core::player_profile::{PlayerMatch, fetch_profile};

/// A loaded history is reused this long before the next `ensure` re-reads it.
const TTL: Duration = Duration::from_secs(5 * 60);

#[derive(Clone, Default)]
pub enum PlayerHistory {
    #[default]
    Idle,
    Loading,
    /// No own Riot ID set in "Cài đặt AI".
    NoPlayer,
    Failed(String),
    Loaded { riot_id: String, matches: Rc<Vec<PlayerMatch>> },
}

#[derive(Default)]
pub struct PlayerHistoryCache {
    pub state: PlayerHistory,
    loading: bool,
    loaded_at: Option<Instant>,
    /// Season + owner the state belongs to; another one drops it.
    key: String,
    generation: u64,
}

impl Global for PlayerHistoryCache {}

/// Starts (re)loading the history unless it is fresh or already loading. Observers of the global
/// re-render when it lands.
pub fn ensure_player_history(set_name: &str, cx: &mut App) {
    let cache = cx.default_global::<PlayerHistoryCache>();
    // The owner can be changed in the settings at any time, so it is part of the key.
    let owner = owner_player();
    let key = format!("{set_name}|{owner:?}");
    if cache.key != key {
        cache.key = key;
        cache.state = PlayerHistory::Idle;
        cache.loaded_at = None;
        cache.loading = false;
        cache.generation += 1;
    }
    let fresh = cache.loaded_at.is_some_and(|at| at.elapsed() < TTL);
    if cache.loading || fresh {
        return;
    }
    cache.loading = true;
    if !matches!(cache.state, PlayerHistory::Loaded { .. }) {
        cache.state = PlayerHistory::Loading;
    }
    let generation = cache.generation;
    let set = set_name.to_string();
    let task = cx.background_spawn(async move {
        let Some((region, riot_id)) = owner else { return anyhow::Ok(None) };
        let profile = fetch_profile(&region, &riot_id, &set, false)?;
        let name = if profile.riot_id.is_empty() { riot_id } else { profile.riot_id.clone() };
        Ok(Some((name, profile.matches)))
    });
    cx.spawn(async move |cx| {
        let result = task.await;
        cx.update(|cx| {
            let cache = cx.default_global::<PlayerHistoryCache>();
            if cache.generation != generation {
                return;
            }
            cache.loading = false;
            cache.loaded_at = Some(Instant::now());
            cache.state = match result {
                Ok(Some((riot_id, matches))) => PlayerHistory::Loaded { riot_id, matches: Rc::new(matches) },
                Ok(None) => PlayerHistory::NoPlayer,
                Err(err) => {
                    eprintln!("{err:#}");
                    PlayerHistory::Failed(format!("{err:#}"))
                }
            };
            // Touch the global so observers re-render.
            cx.refresh_windows();
        });
    })
    .detach();
}

/// Current state (Idle before the first `ensure`).
pub fn player_history(cx: &App) -> PlayerHistory {
    cx.try_global::<PlayerHistoryCache>().map(|c| c.state.clone()).unwrap_or_default()
}
