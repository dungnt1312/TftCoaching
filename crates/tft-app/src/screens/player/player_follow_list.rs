//! "Theo dõi" state of the Player page: the followed Riot IDs (persisted by
//! `tft_core::followed_players_store`). They are listed in the search box's history dropdown
//! ("Đang theo dõi"); no profile is fetched for them in the background.

use super::super::{LookupState, PlayerScreen};
use gpui_kit::*;
use tft_core::followed_players_store::{FollowedPlayer, load_followed, save_followed, toggle_followed};

#[derive(Default)]
pub(crate) struct FollowState {
    pub list: Vec<FollowedPlayer>,
    /// One-line message (e.g. the list is full), cleared on the next follow action.
    pub notice: Option<String>,
}

impl FollowState {
    pub fn load() -> Self {
        Self { list: load_followed(), notice: None }
    }

    pub fn is_followed(&self, region: &str, riot_id: &str) -> bool {
        self.list.iter().any(|p| p.same_as(region, riot_id))
    }

    fn save(&self) {
        if let Err(err) = save_followed(&self.list) {
            eprintln!("{err:#}");
        }
    }
}

impl PlayerScreen {
    /// Follows / unfollows the profile on screen.
    pub(crate) fn toggle_follow_current(&mut self, cx: &mut Context<Self>) {
        let LookupState::Result(profile, ..) = &self.state else { return };
        let profile = profile.clone();
        let follow = &mut self.follow;
        follow.notice = None;
        match toggle_followed(&mut follow.list, &profile.region, &profile.riot_id) {
            Ok(_) => follow.save(),
            Err(err) => follow.notice = Some(format!("{err:#}")),
        }
        cx.notify();
    }
}
