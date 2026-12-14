//! Parts of the "Lịch sử đấu" page. `PlayerScreen` (in `player_screen.rs`) owns the lookup and
//! filter state; these modules lay the page out and render the profile + its insights.
//! Page layout: `player_page_layout` (top bar, columns, tabs, match list) assembling
//! `player_profile_card` (left), `player_lp_trend_card` + `player_recent_matches_card` (right),
//! `player_match_row` / `player_match_detail_panel` (match tab), `player_match_recap_tab` /
//! `player_match_timeline_tab` / `player_match_round_tab` (round-by-round tabs), `player_overview_cards` /
//! `player_top_picks` (Thống Kê tab) and `player_history_insights_view` (Insight tab).

pub mod player_follow_list;
pub mod player_follow_strip;
pub mod player_history_insights_view;
pub mod player_lookup_actions;
pub mod player_lp_trend_card;
pub mod player_match_actions;
pub mod player_match_detail_panel;
pub mod player_match_lobby_view;
pub mod player_match_modal;
pub mod player_match_recap_tab;
pub mod player_match_round_board;
pub mod player_match_round_chart;
pub mod player_match_round_tab;
pub mod player_match_row;
pub mod player_match_search;
pub mod player_match_summary_text;
pub mod player_match_timeline_state;
pub mod player_match_timeline_tab;
pub mod player_overview_cards;
pub mod player_page_layout;
pub mod player_profile_card;
pub mod player_profile_icon_view;
pub mod player_region_picker;
pub mod player_trait_tier_badge;
pub mod player_rank_emblem_view;
pub mod player_rank_format;
pub mod player_recent_matches_card;
pub mod player_search_history_actions;
pub mod player_search_history_dropdown;
pub mod player_search_history_entries;
pub mod player_style_view;
pub mod player_time_format;
pub mod player_top_picks;
pub mod player_view_cache;
