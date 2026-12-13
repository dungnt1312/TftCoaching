//! The app owner's own account ("anh"): the Riot ID + server set in Cài đặt > Tài khoản
//! (`owner_riot_id` / `owner_region` of the settings file), never the player last searched on the
//! Người chơi page (that may be anyone). Without a saved server, the region comes from where that
//! Riot ID was looked up or followed before, falling back to the default server.

use crate::followed_players_store::load_followed;
use crate::llm_chat_tool_player::FALLBACK_REGION;
use crate::llm_provider_settings::load_llm_settings;
use crate::player_profile::load_last_search;
use crate::player_search_history_store::load_history;

/// (region, Riot ID) of the configured owner; `None` when no Riot ID is configured.
pub fn owner_player() -> Option<(String, String)> {
    owner_player_region_hint().map(|(region, riot_id)| (region.unwrap_or_else(|| FALLBACK_REGION.to_string()), riot_id))
}

/// Like `owner_player`, but the region is `None` when neither the settings nor an earlier lookup /
/// follow tells which server the Riot ID is on (callers may then keep the region already selected
/// instead of forcing the default server).
pub fn owner_player_region_hint() -> Option<(Option<String>, String)> {
    let settings = load_llm_settings();
    let riot_id = settings.owner_riot_id.trim().to_string();
    if riot_id.is_empty() {
        return None;
    }
    if !settings.owner_region.trim().is_empty() {
        return Some((Some(settings.owner_region.trim().to_uppercase()), riot_id));
    }
    let known: Vec<(String, String)> = load_history()
        .into_iter()
        .map(|e| (e.region, e.riot_id))
        .chain(load_followed().into_iter().map(|f| (f.region, f.riot_id)))
        .chain(load_last_search())
        .collect();
    Some((known_region(&riot_id, &known), riot_id))
}

/// Region of `riot_id` among `known` (region, Riot ID) pairs, most relevant first; `None` when it
/// was never seen.
pub fn known_region(riot_id: &str, known: &[(String, String)]) -> Option<String> {
    known.iter().find(|(_, id)| id.trim().eq_ignore_ascii_case(riot_id.trim())).map(|(region, _)| region.clone())
}

/// Region of `riot_id` among `known`; the default server when it was never seen.
pub fn region_for(riot_id: &str, known: &[(String, String)]) -> String {
    known_region(riot_id, known).unwrap_or_else(|| FALLBACK_REGION.to_string())
}

#[cfg(test)]
mod tests {
    use super::region_for;

    #[test]
    fn region_comes_from_a_known_lookup_else_default() {
        let known = vec![("NA1".to_string(), "Friend#NA".to_string()), ("KR".to_string(), "me#TAG".to_string())];
        assert_eq!(region_for("Me#tag", &known), "KR");
        assert_eq!(region_for("Nobody#X", &known), "VN2");
        assert_eq!(super::known_region("Nobody#X", &known), None);
        assert_eq!(super::known_region("me#tag", &known).as_deref(), Some("KR"));
    }
}
