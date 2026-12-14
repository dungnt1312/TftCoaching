//! "Phân tích thêm" card: the query split by +1 traits / player level / server / rank, picked
//! with toggles (only the picked split is fetched). +1 rows: boards with spare units of a trait
//! (emblem / extra unit) vs none. Level rows: share of boards ending at that level. Server / rank rows: stats there plus "×popularity" = how much
//! more common the query is there than overall.

use super::super::ExplorerScreen;
use super::explorer_tables::{stat_cells, stat_value};
use crate::design_tokens::{text_size, tokens};
use crate::game_icons::{IconKind, game_icon};
use crate::screens::comps_screen::comps::rank_label;
use crate::ui::ui_layout::toggle_button;
use crate::ui::ui_table_sort::SortableTables as _;
use gpui_kit::component::h_flex;
use gpui_kit::*;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::metatft_explorer_result::ExplorerResult;
use tft_core::metatft_explorer_splits::{SplitKind, SplitRow};

const TABLE: &str = "explorer-table-splits";

fn split_title(kind: SplitKind) -> &'static str {
    match kind {
        SplitKind::ExtraTraits => "+1 Tộc hệ",
        SplitKind::Level => "Cấp",
        SplitKind::Server => "Server",
        SplitKind::Rank => "Rank",
    }
}

/// MetaTFT's short server names ("VN2" → "VN", "LA1" → "LAN", "SG2" → "SEA").
fn server_label(id: &str) -> String {
    match id {
        "LA1" => "LAN".into(),
        "LA2" => "LAS".into(),
        "OC1" => "OCE".into(),
        "EUN1" => "EUNE".into(),
        "SG2" => "SEA".into(),
        other => other.trim_end_matches(|c: char| c.is_ascii_digit()).to_string(),
    }
}

impl ExplorerScreen {
    pub(crate) fn render_splits_table(&self, snapshot: &MetaSnapshot, result: &ExplorerResult, cx: &mut Context<Self>) -> Div {
        let toolbar = h_flex().gap(px(4.)).children(SplitKind::ALL.map(|kind| {
            toggle_button(SharedString::from(format!("explorer-split-{}", kind.endpoint())), split_title(kind), kind == self.options.split, false, cx)
                .on_click(cx.listener(move |this, _, _, cx| this.set_split(kind, cx)))
        }));
        let hint = match result.split {
            SplitKind::ExtraTraits => "Dư tướng tộc (ấn, tướng thừa) so với vừa đủ mốc",
            SplitKind::Level if self.query.level.is_some() => "%: số ván kết thúc ở cấp đó (bỏ qua điều kiện Cấp)",
            SplitKind::Level => "%: số ván kết thúc ở cấp đó",
            _ => "×: phổ biến so với trung bình (×1 = như mọi nơi)",
        };
        let base = result.split.reference_avg(&result.splits, result.stats.avg_place);
        let sorted = self.table_sorts().sorted(TABLE, &result.splits, |r, col| stat_value(&r.stats, col));
        let rows = sorted.into_iter().map(|r| render_split_row(r, base, result.split, snapshot, cx).into_any_element()).collect();
        self.table_card(format!("Phân tích thêm: {}", split_title(result.split)), Some(toolbar), hint, TABLE, rows, cx)
    }
}

fn render_split_row(row: &SplitRow, base: f64, split: SplitKind, snapshot: &MetaSnapshot, cx: &App) -> Div {
    let tk = tokens(cx);
    let label = match (split, &row.key) {
        (SplitKind::ExtraTraits, Some(id)) => h_flex().gap(px(6.)).items_center().child(game_icon(snapshot, IconKind::Trait, id, 22., cx)).child(format!("+{} {}", row.extra, snapshot.trait_name(id))),
        (SplitKind::ExtraTraits, None) => h_flex().child("Không dư tướng tộc nào"),
        (SplitKind::Level, key) => h_flex().child(format!("Cấp {}", key.as_deref().unwrap_or("?"))),
        (SplitKind::Server, key) => h_flex().child(server_label(key.as_deref().unwrap_or(""))),
        (SplitKind::Rank, key) => h_flex().child(rank_label(key.as_deref().unwrap_or(""))),
    };
    let side = match row.popularity {
        Some(p) => format!("×{p:.2}"),
        None => format!("{:.1}%", row.share * 100.),
    };
    h_flex()
        .items_center()
        .gap(px(6.))
        .px(px(6.))
        .py(px(4.))
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .justify_between()
                .gap(px(6.))
                .child(label.min_w_0().overflow_hidden().whitespace_nowrap())
                .child(div().flex_none().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(side)),
        )
        .children(stat_cells(&row.stats, base, cx))
}
