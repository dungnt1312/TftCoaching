//! Parts of the "Đội hình" page: header + filters, list model + expandable rows, lazy detail
//! loading, and one file per detail tab. `CompsScreen` (in `comps_screen.rs`) owns the state; these modules add `impl` blocks.

pub mod comp_augments_view;
pub mod comp_detail_view;
pub mod compact_detail_tabs;
pub mod comp_row;
pub mod comp_row_board_actions;
pub mod comp_search_dropdown;
pub mod comp_row_parts;
pub mod comp_row_units;
pub mod detail_loader;
pub mod detail_widgets;
pub mod detail_tabs;
pub mod data_filter_row;
pub mod ask_ai_prompt;
pub mod filter_chip_widgets;
pub mod filter_toolbar;
pub mod hub_row_parts;
pub mod list_model;
pub mod list_navigation;
pub mod my_comps_tab;
pub mod page_header;
pub mod page_render;
pub mod quick_filter_active_chips;
pub mod quick_filter_panel;
pub mod quick_filter_picker;
pub mod quick_filter_state;
pub mod search_suggestion;
pub mod tab_counters;
pub mod tab_options;
pub mod tab_options_boards;
pub mod tab_options_sidebar;
pub mod tab_plan_extras;
pub mod tab_pro_notes;
pub mod tab_stats_extras;
pub mod tab_traits_ranks;
pub mod tab_units;

/// Vietnamese rank names; unknown ranks (future seasons) fall back to a capitalised raw id.
pub fn rank_label(rank: &str) -> String {
    match rank {
        "IRON" => "Sắt".into(),
        "BRONZE" => "Đồng".into(),
        "SILVER" => "Bạc".into(),
        "GOLD" => "Vàng".into(),
        "PLATINUM" => "Bạch Kim".into(),
        "EMERALD" => "Lục Bảo".into(),
        "DIAMOND" => "Kim Cương".into(),
        "MASTER" => "Cao Thủ".into(),
        "GRANDMASTER" => "Đại Cao Thủ".into(),
        "CHALLENGER" => "Thách Đấu".into(),
        "RANKUNKNOWN" | "UNKNOWN" | "" => "Chưa xếp hạng".into(),
        other => {
            let lower = other.to_lowercase();
            let mut chars = lower.chars();
            chars.next().map(|c| c.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        assert_eq!(rank_label("GOLD"), "Vàng");
        assert_eq!(rank_label("UNREAL"), "Unreal");
    }
}
