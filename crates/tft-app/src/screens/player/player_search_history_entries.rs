//! Content of the search box dropdown of the Player page: "Gần đây" (search history),
//! "Đang theo dõi" (followed players) and live name suggestions, filtered by the typed text
//! (accent-insensitive). Pure so the filtering and the keyboard order are unit-tested.

use super::player_time_format::format_ago;
use std::collections::HashMap;
use tft_core::followed_players_store::FollowedPlayer;
use tft_core::player_search::PlayerHit;
use tft_core::player_search_history_store::SearchHistoryEntry;
use tft_core::text_search::normalize;

/// Live suggestions shown at most.
const MAX_SUGGESTIONS: usize = 6;
/// Shortest typed name that triggers a live MetaTFT name search.
pub(crate) const MIN_SUGGEST_CHARS: usize = 3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum EntryKind {
    Recent,
    Followed,
    Suggestion,
}

impl EntryKind {
    pub fn section_title(self) -> &'static str {
        match self {
            EntryKind::Recent => "Gần đây",
            EntryKind::Followed => "Đang theo dõi",
            EntryKind::Suggestion => "Gợi ý từ MetaTFT",
        }
    }
}

/// One selectable row; the list order is the keyboard (↑/↓) order.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct DropdownEntry {
    pub kind: EntryKind,
    pub region: String,
    pub riot_id: String,
    /// Right-hand hint: "3 giờ trước" / rank text.
    pub note: String,
}

/// Live-suggestion state: the last fetched hits per typed name (so retyping costs no request).
#[derive(Default)]
pub(crate) struct SuggestState {
    pub cache: HashMap<String, Vec<PlayerHit>>,
    /// Bumped per typed change; a debounced / slow request of an older value is dropped.
    pub seq: u64,
}

/// Name worth a live search: ≥ `MIN_SUGGEST_CHARS` chars and no `#tag` yet. Returns the name.
pub(crate) fn suggest_query(typed: &str) -> Option<String> {
    let typed = typed.trim();
    (typed.chars().count() >= MIN_SUGGEST_CHARS && !typed.contains('#')).then(|| typed.to_string())
}

fn matches_query(riot_id: &str, query: &str) -> bool {
    query.is_empty() || normalize(riot_id).contains(query)
}

pub(crate) fn build_entries(recent: &[SearchHistoryEntry], followed: &[FollowedPlayer], hits: &[PlayerHit], typed: &str, now_ms: u64) -> Vec<DropdownEntry> {
    let query = normalize(typed.trim());
    let mut out: Vec<DropdownEntry> = recent
        .iter()
        .filter(|e| matches_query(&e.riot_id, &query))
        .map(|e| DropdownEntry { kind: EntryKind::Recent, region: e.region.clone(), riot_id: e.riot_id.clone(), note: format_ago(e.last_viewed_ms, now_ms) })
        .collect();
    out.extend(
        followed
            .iter()
            .filter(|p| matches_query(&p.riot_id, &query))
            .map(|p| DropdownEntry { kind: EntryKind::Followed, region: p.region.clone(), riot_id: p.riot_id.clone(), note: String::new() }),
    );
    let known: Vec<FollowedPlayer> = out.iter().map(|e| FollowedPlayer::new(&e.region, &e.riot_id)).collect();
    let fresh = hits.iter().filter(|h| !known.iter().any(|k| k.same_as(&h.region, &h.riot_id))).take(MAX_SUGGESTIONS);
    out.extend(fresh.map(|h| DropdownEntry { kind: EntryKind::Suggestion, region: h.region.clone(), riot_id: h.riot_id.clone(), note: h.rating.clone() }));
    out
}

/// Next keyboard selection: `delta` = +1 (↓) / −1 (↑); ↓ from nothing picks the first row, ↑
/// from the first row deselects (back to the typed text); it never wraps past the ends.
pub(crate) fn move_selection(current: Option<usize>, delta: i32, len: usize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    match (current, delta) {
        (None, d) if d > 0 => Some(0),
        (None, _) => None,
        (Some(0), d) if d < 0 => None,
        (Some(i), d) if d < 0 => Some(i - 1),
        (Some(i), _) => Some((i + 1).min(len - 1)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recent(id: &str) -> SearchHistoryEntry {
        SearchHistoryEntry { region: "VN2".into(), riot_id: id.into(), last_viewed_ms: 1000 }
    }

    #[test]
    fn filters_accent_insensitively_and_orders_sections() {
        let followed = [FollowedPlayer::new("KR", "Hàng Xóm#KR1")];
        let hits = [PlayerHit { region: "VN2".into(), riot_id: "Hang Tot#VN2".into(), rating: "GOLD".into(), games: 3 }];
        let entries = build_entries(&[recent("Hàng Hóa#1"), recent("Zed#2")], &followed, &hits, "hang", 61_000);
        let kinds: Vec<_> = entries.iter().map(|e| e.kind).collect();
        assert_eq!(kinds, [EntryKind::Recent, EntryKind::Followed, EntryKind::Suggestion]);
        assert_eq!(entries[0].note, "1 phút trước");
    }

    #[test]
    fn suggestion_already_in_history_is_not_repeated() {
        let hits = [PlayerHit { region: "vn2".into(), riot_id: "zed#2".into(), rating: String::new(), games: 0 }];
        let entries = build_entries(&[recent("Zed#2")], &[], &hits, "zed", 0);
        assert_eq!(entries.len(), 1);
    }

    #[test]
    fn empty_query_lists_everything() {
        assert_eq!(build_entries(&[recent("A#1"), recent("B#1")], &[], &[], "  ", 0).len(), 2);
    }

    #[test]
    fn suggest_needs_three_chars_and_no_tag() {
        assert_eq!(suggest_query(" Abc "), Some("Abc".into()));
        assert_eq!(suggest_query("ab"), None);
        assert_eq!(suggest_query("Abc#VN2"), None);
    }

    #[test]
    fn selection_moves_without_wrapping() {
        assert_eq!(move_selection(None, 1, 3), Some(0));
        assert_eq!(move_selection(Some(2), 1, 3), Some(2));
        assert_eq!(move_selection(Some(0), -1, 3), None);
        assert_eq!(move_selection(Some(2), -1, 3), Some(1));
        assert_eq!(move_selection(None, -1, 3), None);
        assert_eq!(move_selection(Some(0), 1, 0), None);
    }
}
