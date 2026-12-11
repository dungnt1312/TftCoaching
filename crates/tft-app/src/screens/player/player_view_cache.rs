//! Per-render work of the player page that only changes with the profile / queue filter / match
//! search text: the play-style tags and the filtered match list. Computed once per change.

use std::rc::Rc;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::player_profile::PlayerProfile;
use tft_core::player_profile_insights::QueueFilter;
use tft_core::player_style_tags::{STYLE_GAMES, PlayerStyle, player_style};

use super::player_match_search::match_has_text;

/// Identity of the shown profile (its allocation + size); the cache is also dropped explicitly
/// whenever the profile / snapshot / filters change (`invalidate`).
fn profile_key(profile: &Rc<PlayerProfile>) -> (usize, usize) {
    (Rc::as_ptr(profile) as usize, profile.matches.len())
}

#[derive(Default)]
pub(crate) struct PlayerViewCache {
    style: Option<((usize, usize, QueueFilter), Rc<PlayerStyle>)>,
    /// Indices into `profile.matches` accepted by the queue filter + search text.
    rows: Option<((usize, usize, QueueFilter, String), Rc<Vec<usize>>)>,
}

impl PlayerViewCache {
    pub(crate) fn invalidate(&mut self) {
        *self = Self::default();
    }

    /// Style over the selected queue's latest `STYLE_GAMES` matches.
    pub(crate) fn style(&mut self, profile: &Rc<PlayerProfile>, queue: QueueFilter, snapshot: &MetaSnapshot) -> Rc<PlayerStyle> {
        let (a, b) = profile_key(profile);
        let key = (a, b, queue);
        if let Some((k, v)) = &self.style {
            if *k == key {
                return v.clone();
            }
        }
        let recent: Vec<_> = profile.matches.iter().filter(|m| queue.accepts(m.queue_id)).take(STYLE_GAMES).cloned().collect();
        let value = Rc::new(player_style(&recent, snapshot));
        self.style = Some((key, value.clone()));
        value
    }

    /// Indices of the matches shown in the history list (queue filter + normalized search text).
    pub(crate) fn rows(&mut self, profile: &Rc<PlayerProfile>, queue: QueueFilter, query: &str, snapshot: &MetaSnapshot) -> Rc<Vec<usize>> {
        let (a, b) = profile_key(profile);
        let key = (a, b, queue, query.to_string());
        if let Some((k, v)) = &self.rows {
            if *k == key {
                return v.clone();
            }
        }
        let value: Rc<Vec<usize>> =
            Rc::new(profile.matches.iter().enumerate().filter(|(_, m)| queue.accepts(m.queue_id) && match_has_text(snapshot, m, query)).map(|(i, _)| i).collect());
        self.rows = Some((key, value.clone()));
        value
    }
}
