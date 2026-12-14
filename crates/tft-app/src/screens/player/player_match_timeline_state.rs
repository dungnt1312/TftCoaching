//! Round-by-round recording of the open match ("Tổng kết" / "Dòng thời gian" / "Chi tiết vòng"):
//! its background download, the selected round and the chart's view options. Only matches played
//! with MetaTFT's app running have one (`PlayerMatch::timeline_url`); the others never show these
//! tabs.

use super::super::LookupState;
use super::player_match_detail_panel::{DetailState, DetailTab};
use crate::design_tokens::tokens;
use crate::screens::player_screen::PlayerScreen;
use gpui_kit::*;
use std::collections::HashMap;
use std::rc::Rc;
use tft_core::match_timeline::MatchTimeline;
use tft_core::match_timeline_parsing::fetch_match_timeline;
use tft_core::match_timeline_summary::{summarize_timeline, timeline_notes};
use tft_core::match_analysis::AnalysisNote;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::player_profile::PlayerMatch;

pub(crate) enum TimelineState {
    Loading,
    Error(String),
    Ready(Rc<MatchTimeline>),
}

#[derive(Default)]
pub(crate) struct TimelineView {
    /// By recording URL: two players of one lobby have different recordings of the same match.
    loaded: HashMap<String, TimelineState>,
    /// Round picked in "Chi tiết vòng"; `None` = the loss that cost the most (else the last).
    round: Option<usize>,
    /// Round list of "Chi tiết vòng", kept on the selected round.
    pub(crate) round_scroll: ScrollHandle,
    /// Chart: health instead of place.
    pub(crate) by_health: bool,
    /// Chart: Riot ID highlighted by hovering its name.
    pub(crate) hovered: Option<String>,
}

impl PlayerScreen {
    /// The tab to show for `m`: a round tab falls back to the lobby when the match has no recording.
    pub(crate) fn shown_detail_tab(&self, m: &PlayerMatch) -> DetailTab {
        if self.detail_tab.needs_recording() && m.timeline_url.is_empty() { DetailTab::Lobby } else { self.detail_tab }
    }

    /// The open match's history entry.
    fn open_match(&self) -> Option<&PlayerMatch> {
        let LookupState::Result(profile, ..) = &self.state else { return None };
        let open = self.expanded.as_deref()?;
        profile.matches.iter().find(|m| m.match_id == open)
    }

    fn recording(&self, url: &str) -> Option<Rc<MatchTimeline>> {
        match self.timeline.loaded.get(url) {
            Some(TimelineState::Ready(t)) => Some(t.clone()),
            _ => None,
        }
    }

    /// A match was opened: forget the round picked in the previous one, and download its recording when it has one
    /// (a failed download is tried again).
    pub(crate) fn open_timeline(&mut self, m: &PlayerMatch, cx: &mut Context<Self>) {
        self.timeline.round = None;
        self.timeline.hovered = None;
        let url = m.timeline_url.clone();
        if let Some(t) = self.recording(&url) {
            self.timeline.round_scroll.scroll_to_item(self.selected_round(&t));
        }
        if url.is_empty() || matches!(self.timeline.loaded.get(&url), Some(TimelineState::Ready(..) | TimelineState::Loading)) {
            return;
        }
        self.timeline.loaded.insert(url.clone(), TimelineState::Loading);
        let (match_id, placement, request) = (m.match_id.clone(), m.placement, url.clone());
        let task = cx.background_spawn(async move { fetch_match_timeline(&request, placement) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            this.update(cx, |screen, cx| {
                let state = match result {
                    Ok(timeline) => {
                        // Only the match on screen owns the list (another may be open by now).
                        if screen.open_match().is_some_and(|m| m.timeline_url == url) {
                            screen.timeline.round_scroll.scroll_to_item(screen.selected_round(&timeline));
                        }
                        TimelineState::Ready(Rc::new(timeline))
                    }
                    Err(err) => TimelineState::Error(format!("{err:#}")),
                };
                screen.timeline.loaded.insert(url, state);
                // The analysis may be there already, without the round notes.
                screen.analyses.remove(&match_id);
                screen.ensure_analysis(&match_id);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Round notes of a match ("Phân tích"), empty without a loaded recording.
    pub(crate) fn round_notes(&self, match_id: &str) -> Vec<AnalysisNote> {
        let LookupState::Result(profile, ..) = &self.state else { return Vec::new() };
        let url = profile.matches.iter().find(|m| m.match_id == match_id).map(|m| m.timeline_url.as_str());
        url.and_then(|url| self.recording(url)).map(|t| timeline_notes(&t)).unwrap_or_default()
    }

    /// Shows one round in "Chi tiết vòng".
    pub(crate) fn select_round(&mut self, index: usize, cx: &mut Context<Self>) {
        self.timeline.round = Some(index);
        self.timeline.round_scroll.scroll_to_item(index);
        self.detail_tab = DetailTab::Round;
        cx.notify();
    }

    /// Selected round of a recording, always a valid index.
    pub(crate) fn selected_round(&self, t: &MatchTimeline) -> usize {
        let last = t.rounds.len().saturating_sub(1);
        self.timeline.round.or_else(|| summarize_timeline(t).worst_loss).unwrap_or(last).min(last)
    }

    /// ← / → while "Chi tiết vòng" is shown; false = the key is not ours.
    pub(crate) fn step_round(&mut self, forward: bool, cx: &mut Context<Self>) -> bool {
        let Some(m) = self.open_match() else { return false };
        if self.shown_detail_tab(m) != DetailTab::Round {
            return false;
        }
        let Some(t) = self.recording(&m.timeline_url) else { return false };
        let at = self.selected_round(&t);
        let next = if forward { (at + 1).min(t.rounds.len().saturating_sub(1)) } else { at.saturating_sub(1) };
        self.select_round(next, cx);
        true
    }

    /// Final place by Riot ID, once the lobby is loaded.
    pub(crate) fn final_places(&self, match_id: &str) -> HashMap<String, u8> {
        match self.details.get(match_id) {
            Some(DetailState::Ready(d)) => d.players.iter().map(|p| (p.riot_id.to_lowercase(), p.placement)).collect(),
            _ => HashMap::new(),
        }
    }

    /// Body of the three round tabs, or the loading / error line.
    pub(crate) fn render_round_tab(&self, snapshot: &MetaSnapshot, m: &PlayerMatch, tab: DetailTab, cx: &mut Context<Self>) -> AnyElement {
        let tk = tokens(cx);
        match self.timeline.loaded.get(&m.timeline_url) {
            None | Some(TimelineState::Loading) => div().text_color(tk.text_secondary).child("Đang tải dữ liệu từng vòng...").into_any_element(),
            Some(TimelineState::Error(message)) => div().text_color(tk.danger).child(format!("Không tải được dữ liệu từng vòng: {message}")).into_any_element(),
            Some(TimelineState::Ready(t)) => {
                let t = t.clone();
                match tab {
                    DetailTab::Timeline => self.render_timeline_table(snapshot, &t, cx).into_any_element(),
                    DetailTab::Round => self.render_round_detail(snapshot, &t, cx).into_any_element(),
                    _ => self.render_recap(snapshot, m, &t, cx).into_any_element(),
                }
            }
        }
    }
}
