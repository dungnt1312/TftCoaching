//! Content of the search box dropdown of the "Lịch sử đấu" page (MetaTFT's look: one row per
//! player with profile icon, Riot ID, server + rank): the owner's own account first, then the
//! search history, followed players and live MetaTFT name suggestions, filtered by the typed text
//! (accent-insensitive). Pure so the filtering and the keyboard order are unit-tested.

use std::collections::HashMap;
use tft_core::followed_players_store::FollowedPlayer;
use tft_core::player_search::PlayerHit;
use tft_core::player_search_history_store::SearchHistoryEntry;
use tft_core::text_search::normalize;

/// Live suggestions shown at most.
const MAX_SUGGESTIONS: usize = 6;
/// Shortest typed name that triggers a live MetaTFT name search.
pub(crate) const MIN_SUGGEST_CHARS: usize = 3;
/// Longest typed text still sent to the name search. A Riot game name has at most 16 characters;
/// anything much longer is a mis-paste (maybe a password or key) and must not leave the machine.
const MAX_SUGGEST_CHARS: usize = 40;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum EntryKind {
    /// The account set in Cài đặt › Tài khoản ("Bạn").
    Owner,
    Recent,
    Followed,
    Suggestion,
}

/// One selectable row; the list order is the keyboard (↑/↓) order.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct DropdownEntry {
    pub kind: EntryKind,
    pub region: String,
    pub riot_id: String,
    /// "GOLD I 34 LP" when known (search history / MetaTFT suggestion), else empty.
    pub rank_text: String,
    /// League profile icon id, 0 when unknown.
    pub icon_id: u32,
}

/// Live-suggestion state: the last fetched hits per typed name (so retyping costs no request).
#[derive(Default)]
pub(crate) struct SuggestState {
    pub cache: HashMap<String, Vec<PlayerHit>>,
    /// Bumped per typed change; a debounced / slow request of an older value is dropped.
    pub seq: u64,
}

/// Name worth a live search: `MIN_SUGGEST_CHARS`..=`MAX_SUGGEST_CHARS` chars and no `#tag` yet.
/// Returns the name.
pub(crate) fn suggest_query(typed: &str) -> Option<String> {
    let typed = typed.trim();
    ((MIN_SUGGEST_CHARS..=MAX_SUGGEST_CHARS).contains(&typed.chars().count()) && !typed.contains('#')).then(|| typed.to_string())
}

/// Cache key of a typed name: trimmed + lower-cased only. Accents and punctuation stay, because the
/// result filter (`hits_named`) keeps just the names equal to the typed text with accents.
pub(crate) fn suggest_cache_key(name: &str) -> String {
    name.trim().to_lowercase()
}

fn matches_query(riot_id: &str, query: &str) -> bool {
    query.is_empty() || normalize(riot_id).contains(query)
}

/// Rows for `typed`: owner, history, followed, then MetaTFT hits not already listed. Rank + icon
/// come from the history (saved by a lookup) or `known` (looked up by name for rows without them).
pub(crate) fn build_entries(owner: Option<&(String, String)>, recent: &[SearchHistoryEntry], known: &[SearchHistoryEntry], followed: &[FollowedPlayer], hits: &[PlayerHit], typed: &str) -> Vec<DropdownEntry> {
    let query = normalize(typed.trim());
    let known_rank = |region: &str, riot_id: &str| -> (String, u32) {
        recent.iter().chain(known).filter(|e| !e.rank_text.is_empty() || e.profile_icon_id > 0).find(|e| FollowedPlayer::new(&e.region, &e.riot_id).same_as(region, riot_id)).map(|e| (e.rank_text.clone(), e.profile_icon_id)).unwrap_or_default()
    };
    let mut out: Vec<DropdownEntry> = Vec::new();
    let push = |out: &mut Vec<DropdownEntry>, kind: EntryKind, region: &str, riot_id: &str, rank_text: String, icon_id: u32| {
        if matches_query(riot_id, &query) && !out.iter().any(|e| FollowedPlayer::new(&e.region, &e.riot_id).same_as(region, riot_id)) {
            out.push(DropdownEntry { kind, region: region.to_uppercase(), riot_id: riot_id.to_string(), rank_text, icon_id });
        }
    };
    if let Some((region, riot_id)) = owner {
        let (rank, icon) = known_rank(region, riot_id);
        push(&mut out, EntryKind::Owner, region, riot_id, rank, icon);
    }
    for e in recent {
        let (rank, icon) = known_rank(&e.region, &e.riot_id);
        push(&mut out, EntryKind::Recent, &e.region, &e.riot_id, rank, icon);
    }
    for p in followed {
        let (rank, icon) = known_rank(&p.region, &p.riot_id);
        push(&mut out, EntryKind::Followed, &p.region, &p.riot_id, rank, icon);
    }
    let listed = out.len();
    for h in hits {
        if out.len() - listed >= MAX_SUGGESTIONS {
            break;
        }
        push(&mut out, EntryKind::Suggestion, &h.region, &h.riot_id, h.rating.clone(), h.profile_icon_id);
    }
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
        SearchHistoryEntry { region: "VN2".into(), riot_id: id.into(), last_viewed_ms: 1000, rank_text: String::new(), profile_icon_id: 0 }
    }

    fn hit(region: &str, id: &str, rating: &str) -> PlayerHit {
        PlayerHit { region: region.into(), riot_id: id.into(), rating: rating.into(), games: 3, profile_icon_id: 7 }
    }

    #[test]
    fn suggestion_cache_key_keeps_accents_and_punctuation() {
        assert_eq!(suggest_cache_key("  Hang "), "hang");
        assert_ne!(suggest_cache_key("Hang"), suggest_cache_key("Hàng"));
        assert_ne!(suggest_cache_key("a.b"), suggest_cache_key("a b"));
        assert_eq!(suggest_cache_key("HÀNG"), suggest_cache_key("hàng"));
    }

    #[test]
    fn filters_accent_insensitively_and_orders_sections() {
        let followed = [FollowedPlayer::new("KR", "Hàng Xóm#KR1")];
        let hits = [hit("VN2", "Hang Tot#VN2", "GOLD")];
        let entries = build_entries(None, &[recent("Hàng Hóa#1"), recent("Zed#2")], &[], &followed, &hits, "hang");
        let kinds: Vec<_> = entries.iter().map(|e| e.kind).collect();
        assert_eq!(kinds, [EntryKind::Recent, EntryKind::Followed, EntryKind::Suggestion]);
        assert_eq!(entries[2].rank_text, "GOLD");
        assert_eq!(entries[2].icon_id, 7);
    }

    #[test]
    fn owner_comes_first_with_its_saved_rank_and_is_not_repeated() {
        let mut me = recent("Me#VN2");
        me.rank_text = "GOLD I 34 LP".into();
        me.profile_icon_id = 9;
        let owner = ("VN2".to_string(), "me#vn2".to_string());
        let entries = build_entries(Some(&owner), &[recent("Zed#2"), me], &[], &[], &[], "");
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].kind, EntryKind::Owner);
        assert_eq!((entries[0].rank_text.as_str(), entries[0].icon_id), ("GOLD I 34 LP", 9));
    }

    #[test]
    fn suggestion_already_in_history_is_not_repeated() {
        let hits = [hit("vn2", "zed#2", "")];
        let entries = build_entries(None, &[recent("Zed#2")], &[], &[], &hits, "zed");
        assert_eq!(entries.len(), 1);
    }

    #[test]
    fn empty_query_lists_everything() {
        assert_eq!(build_entries(None, &[recent("A#1"), recent("B#1")], &[], &[], &[], "  ").len(), 2);
    }

    #[test]
    fn suggest_needs_three_chars_and_no_tag() {
        assert_eq!(suggest_query(" Abc "), Some("Abc".into()));
        assert_eq!(suggest_query("ab"), None);
        assert_eq!(suggest_query("Abc#VN2"), None);
    }

    #[test]
    fn a_long_paste_is_never_sent_to_the_name_search() {
        assert!(suggest_query(&"a".repeat(MAX_SUGGEST_CHARS)).is_some());
        assert_eq!(suggest_query(&"a".repeat(MAX_SUGGEST_CHARS + 1)), None);
        assert_eq!(suggest_query("sk-proj-0123456789abcdefghijklmnopqrstuvwxyz0123456789"), None);
    }

    #[test]
    fn only_the_listed_suggestions_are_kept_so_only_their_icons_are_fetched() {
        let hits: Vec<PlayerHit> = (0..20).map(|i| hit("VN2", &format!("Zed {i}#VN2"), "")).collect();
        let entries = build_entries(None, &[], &[], &[], &hits, "zed");
        assert_eq!(entries.iter().filter(|e| e.kind == EntryKind::Suggestion).count(), MAX_SUGGESTIONS);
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
