//! Result tabs (MetaTFT's order) and the tool row above each table: cost / item kind / placement /
//! board size filters on the left, "Số ván tối thiểu" and the name search on the right.

use super::super::ExplorerScreen;
use crate::comp_view_parts::{cost_color, search_box};
use crate::design_tokens::{text_size, tokens};
use crate::ui::ui_layout::{toggle_button, underline_tab, underline_tab_strip};
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::meta_snapshot::ItemKind;
use tft_core::metatft_explorer_builds_comps::COMP_SIZES;
use tft_core::metatft_explorer_splits::SplitKind;

/// Rows below this many games are hidden until the user lowers it (MetaTFT's default).
pub const DEFAULT_MIN_GAMES: u64 = 50;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ExplorerTab {
    #[default]
    Units,
    Items,
    Builds,
    Traits,
    Comps,
    ExtraTraits,
    Games,
    Server,
    Rank,
    Level,
}

impl ExplorerTab {
    pub const ALL: [ExplorerTab; 10] = {
        use ExplorerTab::*;
        [Units, Items, Builds, Traits, Comps, ExtraTraits, Games, Server, Rank, Level]
    };

    pub fn label(self) -> &'static str {
        match self {
            ExplorerTab::Units => "Tướng",
            ExplorerTab::Items => "Trang bị",
            ExplorerTab::Builds => "Bộ trang bị",
            ExplorerTab::Traits => "Tộc hệ",
            ExplorerTab::Comps => "Đội hình",
            ExplorerTab::ExtraTraits => "+1 Tộc hệ",
            ExplorerTab::Games => "Trận gần đây",
            ExplorerTab::Server => "Server",
            ExplorerTab::Rank => "Rank",
            ExplorerTab::Level => "Cấp",
        }
    }

    /// Element id and sort key of the tab's table.
    pub fn table_id(self) -> &'static str {
        match self {
            ExplorerTab::Units => "explorer-units",
            ExplorerTab::Items => "explorer-items",
            ExplorerTab::Builds => "explorer-builds",
            ExplorerTab::Traits => "explorer-traits",
            ExplorerTab::Comps => "explorer-comps",
            ExplorerTab::ExtraTraits => "explorer-extra-traits",
            ExplorerTab::Games => "explorer-games",
            ExplorerTab::Server => "explorer-server",
            ExplorerTab::Rank => "explorer-rank",
            ExplorerTab::Level => "explorer-level",
        }
    }

    /// The split this tab shows (fetched when the tab opens).
    pub fn split(self) -> Option<SplitKind> {
        match self {
            ExplorerTab::ExtraTraits => Some(SplitKind::ExtraTraits),
            ExplorerTab::Server => Some(SplitKind::Server),
            ExplorerTab::Rank => Some(SplitKind::Rank),
            ExplorerTab::Level => Some(SplitKind::Level),
            _ => None,
        }
    }

    /// The tab's table in `ExplorerResult::missing`.
    pub fn missing_name(self) -> &'static str {
        match self {
            ExplorerTab::Units => "tướng",
            ExplorerTab::Items => "trang bị",
            ExplorerTab::Builds => "bộ trang bị",
            ExplorerTab::Traits => "tộc hệ",
            ExplorerTab::Comps => "đội hình đầy đủ",
            ExplorerTab::Games => "đội hình",
            _ => "phân tích thêm",
        }
    }

    /// Rows drawn before "Hiện thêm" (boards and comps hold many icons each).
    pub fn page_rows(self) -> usize {
        match self {
            ExplorerTab::Comps | ExplorerTab::Games => 20,
            _ => 60,
        }
    }

    /// "units", "items", "extra-traits"… (dev aid `TFT_EXPLORER_TAB`).
    pub fn from_key(key: &str) -> Option<ExplorerTab> {
        ExplorerTab::ALL.into_iter().find(|t| t.table_id().strip_prefix("explorer-") == Some(key))
    }
}

/// Item kinds offered as filters on the items tab.
const ITEM_KINDS: [(&str, ItemKind); 5] =
    [("Thành phẩm", ItemKind::Completed), ("Ấn", ItemKind::Emblem), ("Tạo Tác", ItemKind::Artifact), ("Ánh Sáng", ItemKind::Radiant), ("Mảnh ghép", ItemKind::Component)];

impl ExplorerScreen {
    pub(crate) fn render_tab_strip(&self, cx: &mut Context<Self>) -> Div {
        let tabs = ExplorerTab::ALL.map(|tab| {
            underline_tab(SharedString::from(format!("tab-{}", tab.table_id())), tab.label(), tab == self.tab, cx).on_click(cx.listener(move |this, _, _, cx| this.set_tab(tab, cx)))
        });
        underline_tab_strip(cx).children(tabs)
    }

    /// Number toggle of the tool row.
    fn number_toggle(&self, id: String, n: u8, active: bool, cx: &mut Context<Self>, set: impl Fn(&mut Self, &mut Context<Self>) + 'static) -> Stateful<Div> {
        toggle_button(SharedString::from(id), n.to_string(), active, false, cx).min_w(px(28.)).justify_center().on_click(cx.listener(move |this, _, _, cx| set(this, cx)))
    }

    /// Filters of the picked tab.
    pub(crate) fn render_tool_row(&self, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let label = |text: &'static str| div().flex_none().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(text);
        let left = h_flex().flex_1().min_w(px(200.)).items_center().flex_wrap().gap(px(6.));
        let left = match self.tab {
            ExplorerTab::Units => left.child(label("Giá:")).children((1..=5u8).map(|cost| {
                self.number_toggle(format!("ex-cost-{cost}"), cost, self.costs.contains(&cost), cx, move |this, cx| this.toggle_cost(cost, cx)).border_color(cost_color(cost))
            })),
            ExplorerTab::Items => left.child(label("Loại:")).children(ITEM_KINDS.map(|(name, kind)| {
                toggle_button(SharedString::from(format!("ex-kind-{kind:?}")), name, self.item_kind == Some(kind), false, cx).on_click(cx.listener(move |this, _, _, cx| {
                    this.item_kind = (this.item_kind != Some(kind)).then_some(kind);
                    this.table_changed(cx);
                }))
            })),
            ExplorerTab::Comps => left
                .child(label("Số tướng:"))
                .children(COMP_SIZES.map(|n| self.number_toggle(format!("ex-size-{n}"), n, n == self.options.comp_size, cx, move |this, cx| this.set_comp_size(n, cx)))),
            ExplorerTab::Games => left.child(label("Hạng:")).children((1..=8u8).map(|place| {
                self.number_toggle(format!("ex-place-{place}"), place, self.placement == Some(place), cx, move |this, cx| {
                    this.placement = (this.placement != Some(place)).then_some(place);
                    this.table_changed(cx);
                })
            })),
            ExplorerTab::Server | ExplorerTab::Rank => left.child(label("Tỉ lệ chơi: 1.00 = phổ biến như mức chung, 2.00 = gấp đôi")),
            ExplorerTab::ExtraTraits => left.child(label("Dư tướng của tộc (ấn, tướng thừa) so với vừa đủ mốc")),
            _ => left,
        };
        h_flex()
            .items_center()
            .flex_wrap()
            .gap(px(10.))
            .py(px(8.))
            .child(left)
            .when(self.tab != ExplorerTab::Games, |d| d.child(label("Số ván tối thiểu:")).child(search_box(&self.min_games, Some(84.), cx)))
            .child(search_box(&self.table_search, Some(220.), cx))
    }
}

#[cfg(test)]
mod tests {
    use super::ExplorerTab;

    #[test]
    fn every_tab_has_its_own_table_and_key() {
        let ids: std::collections::HashSet<_> = ExplorerTab::ALL.iter().map(|t| t.table_id()).collect();
        assert_eq!(ids.len(), ExplorerTab::ALL.len());
        assert_eq!(ExplorerTab::from_key("extra-traits"), Some(ExplorerTab::ExtraTraits));
        assert_eq!(ExplorerTab::from_key("nope"), None);
    }
}
