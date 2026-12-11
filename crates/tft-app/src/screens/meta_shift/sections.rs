//! The two sections of the "Biến động" page: in-patch trends and the diff against the previous
//! patch. Pure view builders over already-computed `CompTrends` / `MetaShift`.

use super::rows::{CompRowData, comp_row, entity_row, signed, signed_color};
use crate::app_navigation::NavTarget;
use crate::comp_view_parts::section_label;
use crate::design_tokens::{text_size, tokens};
use crate::format_helpers::avg_place;
use crate::game_icons::IconKind;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use tft_core::meta_shift_diff::{CompMove, CompTrends, GoneComp, MetaShift, Movers, TrendEntry};
use tft_core::meta_snapshot::{MetaComp, MetaSnapshot};

/// Rows shown per comp list.
const MAX_ROWS: usize = 8;

fn heading(text: impl Into<SharedString>, cx: &App) -> Div {
    div().flex_none().text_size(px(text_size::headline())).font_weight(FontWeight::SEMIBOLD).text_color(tokens(cx).text).child(text.into())
}

fn muted(text: impl Into<SharedString>, cx: &App) -> Div {
    div().flex_none().text_size(px(text_size::body())).text_color(tokens(cx).text_secondary).child(text.into())
}

/// Titled column; two of them sit side by side.
fn column(title: &str, rows: Vec<Stateful<Div>>, cx: &App) -> Div {
    let body = if rows.is_empty() { vec![muted("Không có.", cx).into_any_element()] } else { rows.into_iter().map(IntoElement::into_any_element).collect() };
    v_flex().flex_1().min_w_0().gap(px(6.)).child(section_label(title.to_string(), cx)).children(body)
}

fn two_columns(left: Div, right: Div) -> Div {
    h_flex().flex_none().w_full().items_start().gap(px(16.)).child(left).child(right)
}

fn comp_by_id<'a>(snapshot: &'a MetaSnapshot, id: &str) -> Option<&'a MetaComp> {
    snapshot.comps.iter().find(|c| c.id == id)
}

fn trend_rows(scope: &str, snapshot: &MetaSnapshot, entries: &[TrendEntry], cx: &App) -> Vec<Stateful<Div>> {
    let tk = tokens(cx);
    entries
        .iter()
        .take(MAX_ROWS)
        .filter_map(|e| {
            let comp = comp_by_id(snapshot, &e.comp_id)?;
            let lines = vec![(format!("TB {}", avg_place(comp.stats.avg_place)), tk.text_secondary), (format!("Xu hướng {}", signed(e.trend)), signed_color(e.trend, cx))];
            let data = CompRowData { title: &comp.title, units: &comp.units, tier: comp.tier, target: Some(NavTarget::Comp(comp.id.clone())), lines };
            Some(comp_row(SharedString::from(format!("shift-{scope}-{}", comp.id)), snapshot, data, cx))
        })
        .collect()
}

/// "Xu hướng trong patch X": rising / falling comps of the current snapshot.
pub fn trend_section(snapshot: &MetaSnapshot, trends: &CompTrends, cx: &App) -> Div {
    v_flex()
        .flex_none()
        .gap(px(8.))
        .child(heading(format!("Xu hướng trong patch {}", snapshot.patch), cx))
        .child(muted("Hạng TB những ngày gần đây so với những ngày trước đó trong cùng patch.", cx))
        .child(two_columns(
            column("Đang lên", trend_rows("up", snapshot, &trends.rising, cx), cx),
            column("Đang xuống", trend_rows("down", snapshot, &trends.falling, cx), cx),
        ))
}

fn move_rows(scope: &str, snapshot: &MetaSnapshot, moves: &[CompMove], cx: &App) -> Vec<Stateful<Div>> {
    let tk = tokens(cx);
    moves
        .iter()
        .take(MAX_ROWS)
        .filter_map(|m| {
            let comp = comp_by_id(snapshot, &m.comp_id)?;
            let mut lines = vec![
                (format!("TB {} ({})", avg_place(m.avg_place_now), signed(m.d_avg_place)), signed_color(m.d_avg_place, cx)),
                (format!("Tỉ lệ chọn {:+.2}", m.d_pick_rate), tk.text_secondary),
            ];
            if let Some(d) = m.d_top4 {
                lines.insert(1, (format!("Top 4 {:+.1}%", d * 100.), signed_color(-d, cx)));
            }
            if m.tier_before != m.tier_now {
                lines.push((format!("Hạng {} → {}", m.tier_before.letter(), m.tier_now.letter()), tk.text_secondary));
            }
            let data = CompRowData { title: &comp.title, units: &comp.units, tier: comp.tier, target: Some(NavTarget::Comp(comp.id.clone())), lines };
            Some(comp_row(SharedString::from(format!("shift-{scope}-{}", comp.id)), snapshot, data, cx))
        })
        .collect()
}

fn new_comp_rows(snapshot: &MetaSnapshot, ids: &[String], cx: &App) -> Vec<Stateful<Div>> {
    let tk = tokens(cx);
    ids.iter()
        .take(MAX_ROWS)
        .filter_map(|id| {
            let comp = comp_by_id(snapshot, id)?;
            let lines = vec![(format!("TB {}", avg_place(comp.stats.avg_place)), tk.text_secondary)];
            let data = CompRowData { title: &comp.title, units: &comp.units, tier: comp.tier, target: Some(NavTarget::Comp(comp.id.clone())), lines };
            Some(comp_row(SharedString::from(format!("shift-new-{id}")), snapshot, data, cx))
        })
        .collect()
}

fn gone_comp_rows(snapshot: &MetaSnapshot, gone: &[GoneComp], cx: &App) -> Vec<Stateful<Div>> {
    let tk = tokens(cx);
    gone.iter()
        .take(MAX_ROWS)
        .enumerate()
        .map(|(i, g)| {
            let lines = vec![(format!("Hạng {} patch trước", g.tier.letter()), tk.text_secondary)];
            let data = CompRowData { title: &g.title, units: &g.units, tier: g.tier, target: None, lines };
            comp_row(SharedString::from(format!("shift-gone-{i}")), snapshot, data, cx)
        })
        .collect()
}

fn movers_block(title: &str, scope: &str, kind: IconKind, movers: &Movers, snapshot: &MetaSnapshot, cx: &App) -> Div {
    let rows = |list: &[tft_core::meta_shift_diff::EntityMove], side: &str| -> Vec<Stateful<Div>> {
        list.iter().map(|m| entity_row(SharedString::from(format!("shift-{scope}-{side}-{}-{}", m.id, m.tier)), snapshot, kind, m, cx)).collect()
    };
    v_flex().flex_none().gap(px(8.)).child(heading(title.to_string(), cx)).child(two_columns(
        column("Mạnh lên", rows(&movers.improved, "up"), cx),
        column("Yếu đi", rows(&movers.worsened, "down"), cx),
    ))
}

/// "So với patch trước (prev → cur)": comp moves, new / gone comps, top movers.
pub fn diff_section(snapshot: &MetaSnapshot, previous: &MetaSnapshot, shift: &MetaShift, cx: &App) -> Div {
    let mut section = v_flex().flex_none().gap(px(16.)).child(heading(format!("So với patch trước ({} → {})", previous.patch, snapshot.patch), cx));
    if previous.filter != snapshot.filter {
        section = section.child(muted(
            format!(
                "Lưu ý: patch trước dùng bộ lọc {} · {} ngày, khác bộ lọc hiện tại ({} · {} ngày) nên số liệu chỉ mang tính tham khảo.",
                previous.filter.rank.label(),
                previous.filter.days,
                snapshot.filter.rank.label(),
                snapshot.filter.days
            ),
            cx,
        ));
    }
    section
        .child(two_columns(
            column("Đội hình lên hạng", move_rows("cup", snapshot, &shift.comps_up, cx), cx),
            column("Đội hình tụt hạng", move_rows("cdown", snapshot, &shift.comps_down, cx), cx),
        ))
        .child(two_columns(column("Đội hình mới", new_comp_rows(snapshot, &shift.new_comps, cx), cx), column("Biến mất", gone_comp_rows(snapshot, &shift.gone_comps, cx), cx)))
        .child(movers_block("Tướng", "unit", IconKind::Champion, &shift.units, snapshot, cx))
        .child(movers_block("Trang bị", "item", IconKind::Item, &shift.items, snapshot, cx))
        .child(movers_block("Tộc / Hệ", "trait", IconKind::Trait, &shift.traits, snapshot, cx))
}

/// Shown while the previous patch is loading / when none is stored yet.
pub fn no_previous_note(loading: bool, cx: &App) -> Div {
    let text = if loading {
        "Đang tải dữ liệu patch trước..."
    } else {
        "Chưa có dữ liệu patch trước — app sẽ tự lưu khi MetaTFT chuyển sang patch mới."
    };
    v_flex().flex_none().gap(px(8.)).child(heading("So với patch trước", cx)).child(muted(text, cx))
}
