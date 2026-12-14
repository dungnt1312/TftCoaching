//! "Trang bị": per carry the usual item build next to the best alternatives, then how often each
//! champion appears (with the star split).

use super::detail_widgets::{item_icon, muted, section, unit_link, wrap_row};
use crate::format_helpers::{avg_place, pct};
use crate::design_tokens::{radius, text_size, tokens};
use crate::game_icons::{IconKind, game_icon};
use crate::ui::ui_table_sort::{SortCol, SortValue, SortableTables as _, sort_head};
use super::comp_detail_view::CompDetailView;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::comp_details::{CompDetails, UnitBuild};
use tft_core::meta_snapshot::{CarryBuild, MetaComp, MetaSnapshot};

/// Champions below this play rate are noise in the table.
const MIN_PLAY_RATE: f64 = 0.03;
const MAX_ROWS: usize = 18;
/// Width of the champion column (portrait + ellipsized name).
const NAME_W: f32 = 118.;
const ALT_BUILDS: usize = 3;
const UNITS_TABLE: &str = "comp-units";
/// Star levels below this share are noise ("1★ 1%") and only make the column overflow.
const MIN_STAR_SHARE: f64 = 0.10;

fn same_items(a: &[String], b: &[String]) -> bool {
    let (mut a, mut b) = (a.to_vec(), b.to_vec());
    a.sort();
    b.sort();
    a == b
}

/// Best alternative builds of a carry (different from its usual one).
pub(super) fn alt_builds<'a>(d: &'a CompDetails, carry: &CarryBuild) -> Vec<&'a UnitBuild> {
    d.builds.get(&carry.unit).map(|b| b.iter().filter(|b| !same_items(&b.items, &carry.items)).take(ALT_BUILDS).collect()).unwrap_or_default()
}

impl CompDetailView {
    pub(crate) fn render_units_tab(&self, snapshot: &MetaSnapshot, comp: &MetaComp, d: &CompDetails, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let mut root = v_flex().flex_none().gap(px(16.));

        let carry_blocks: Vec<Div> = comp
            .carries
            .iter()
            .filter_map(|carry| {
                let alts = alt_builds(d, carry);
                (!alts.is_empty() || !carry.items.is_empty()).then(|| {
                    v_flex()
                        .flex_none()
                        .gap(px(6.))
                        .p(px(10.))
                        .rounded(px(radius::MD))
                        .border_1()
                        .border_color(tk.border)
                        .child(h_flex().child(unit_link(
                            "ut-carry",
                            &carry.unit,
                            h_flex()
                                .gap(px(8.))
                                .items_center()
                                .child(game_icon(snapshot, IconKind::Champion, &carry.unit, 30., cx))
                                .child(div().font_weight(FontWeight::SEMIBOLD).child(snapshot.unit_name(&carry.unit))),
                        )))
                        .child(build_line("Bản chính", &carry.items, carry.avg_place, None, snapshot, &carry.unit, cx))
                        .children(alts.into_iter().enumerate().map(|(i, b)| {
                            build_line(&format!("Thay thế {}", i + 1), &b.items, b.avg_place, Some(b.place_change), snapshot, &carry.unit, cx)
                        }))
                })
            })
            .collect();
        let has_builds = !carry_blocks.is_empty();
        if has_builds {
            root = root.child(section("Trang bị chủ lực & phương án thay thế", cx).children(carry_blocks));
        }
        let units = self.table_sorts().sorted(UNITS_TABLE, d.units.iter().filter(|u| u.play_rate >= MIN_PLAY_RATE).take(MAX_ROWS), |u, col| match col {
            SortCol::Play => u.play_rate.into(),
            SortCol::Avg => u.avg_place.into(),
            _ => SortValue::text(&snapshot.unit_name(&u.unit)),
        });
        let has_units = !units.is_empty();
        if has_units {
            let head = |w: f32, label: &'static str, col: SortCol| div().flex_none().w(px(w)).flex().child(sort_head(self, UNITS_TABLE, col, label, cx));
            let header = h_flex()
                .gap(px(8.))
                .px(px(8.))
                .text_size(px(text_size::micro()))
                .text_color(tk.text_secondary)
                .child(head(NAME_W, "Tướng", SortCol::Name))
                .child(head(46., "Chơi", SortCol::Play))
                .child(head(50., "Hạng TB", SortCol::Avg))
                .child(div().flex_1().min_w_0().child("Sao"));
            root = root.child(section("Tướng trong đội hình", cx).child(header).children(units.into_iter().map(|u| {
                let stars: Vec<String> = u.stars.iter().filter(|s| s.share >= MIN_STAR_SHARE).map(|s| format!("{}★ {}", s.star, pct(s.share))).collect();
                h_flex()
                    .flex_none()
                    .gap(px(8.))
                    .items_center()
                    .px(px(8.))
                    .py(px(3.))
                    .rounded(px(radius::MD))
                    .when(comp.units.contains(&u.unit), |r| r.bg(tk.fill_secondary))
                    .child(
                        unit_link(
                            "ut-row",
                            &u.unit,
                            h_flex()
                                .w_full()
                                .gap(px(8.))
                                .items_center()
                                .child(game_icon(snapshot, IconKind::Champion, &u.unit, 28., cx))
                                .child(div().flex_1().min_w_0().truncate().text_size(px(text_size::caption())).child(snapshot.unit_name(&u.unit))),
                        )
                        .w(px(NAME_W)),
                    )
                    .child(div().flex_none().w(px(46.)).child(pct(u.play_rate)))
                    .child(div().flex_none().w(px(50.)).child(avg_place(u.avg_place)))
                    .child(wrap_row(6.).flex_1().min_w_0().text_size(px(text_size::caption())).text_color(tk.text_secondary).children(stars.into_iter().map(|s| div().flex_none().child(s))))
            })));
        }

        // Set mechanic: units of this comp that must be unlocked in-game first.
        let locked: Vec<(&String, &tft_core::meta_snapshot::UnitUnlock)> =
            comp.units.iter().filter_map(|u| snapshot.units.get(u).and_then(|i| i.unlock.as_ref()).map(|l| (u, l))).collect();
        let has_locked = !locked.is_empty();
        if has_locked {
            root = root.child(section(&format!("Tướng cần mở khóa ({})", locked.len()), cx).children(locked.into_iter().map(|(unit, unlock)| {
                h_flex()
                    .items_start()
                    .gap(px(10.))
                    .child(crate::game_icons::game_icon_card(snapshot, IconKind::Champion, unit, 36., "ut-unlock", cx))
                    .child(div().flex_1().min_w_0().child(crate::entity_hover_card::unlock_block(unlock, cx)))
            })));
        }

        if !has_units && !has_builds && !has_locked {
            root = root.child(muted("Chưa có dữ liệu tướng/trang bị cho đội hình này.", cx));
        }
        root
    }
}

/// "label  [3 item icons]  hạng TB 3.0 (-1.2)".
pub(super) fn build_line(label: &str, items: &[String], avg: f64, change: Option<f64>, snapshot: &MetaSnapshot, unit: &str, cx: &App) -> Div {
    let tk = tokens(cx);
    let scope = format!("build-{unit}-{label}");
    let delta = change.map(|c| format!(" ({c:+.2})")).unwrap_or_default();
    wrap_row(8.)
        .child(div().flex_none().w(px(76.)).text_size(px(text_size::micro())).text_color(tk.text_secondary).child(label.to_string()))
        .child(h_flex().flex_none().gap(px(4.)).children(items.iter().enumerate().map(|(i, item)| item_icon(snapshot, &format!("{scope}-{i}"), item, 28., cx))))
        .child(div().text_size(px(text_size::caption())).child(format!("hạng TB {}{delta}", avg_place(avg))))
}
