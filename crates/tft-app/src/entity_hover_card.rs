//! MetaTFT-style hover cards: hovering a champion / item / trait / augment icon or name shows a
//! details card (stats, ability, recipe, meta numbers). Cards are GPUI views built only when a
//! tooltip opens (`with_card`), reading the installed snapshot from `CurrentSnapshot`.

use crate::app_navigation::NavTarget;
use crate::comp_view_parts::cost_color;
use crate::design_tokens::{grade_color, radius, text_size, tokens};
use crate::format_helpers::{avg_place, fmt_games, pct};
use crate::game_icons::{CurrentSnapshot, IconKind, game_icon};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use std::time::Duration;
use tft_core::meta_snapshot::{CompStats, ItemKind, MetaSnapshot, UnitBaseStats};

const CARD_W: f32 = 330.;
const SHOW_DELAY: Duration = Duration::from_millis(250);
/// Completed items listed under a component ("builds into").
const MAX_BUILDS_INTO: usize = 14;
/// Champions listed under a trait.
const MAX_TRAIT_UNITS: usize = 16;

/// Hover card of one entity (the tooltip view).
pub struct EntityCard {
    kind: IconKind,
    id: String,
    /// Footer line for clickable wrappers ("Bấm để xem chi tiết").
    hint: Option<SharedString>,
}

/// Adds the hover card of `(kind, id)` to `el` (shown after a short delay, built only on hover).
pub fn with_card(el: Stateful<Div>, kind: IconKind, id: &str) -> Stateful<Div> {
    attach(el, kind, id, None)
}

/// Like `with_card`, with the "click to open" hint (wrapper navigates on click).
pub fn with_card_hint(el: Stateful<Div>, kind: IconKind, id: &str) -> Stateful<Div> {
    attach(el, kind, id, Some("Bấm để xem chi tiết".into()))
}

/// Like `with_card`, with a custom footer line ("Bấm để bỏ").
pub fn with_card_note(el: Stateful<Div>, kind: IconKind, id: &str, note: &'static str) -> Stateful<Div> {
    attach(el, kind, id, Some(note.into()))
}

/// Entity behind a navigation target (`None` for pages and comps).
pub fn entity_of(target: &NavTarget) -> Option<(IconKind, &str)> {
    match target {
        NavTarget::Unit(id) => Some((IconKind::Champion, id)),
        NavTarget::Item(id) => Some((IconKind::Item, id)),
        NavTarget::Trait(id) => Some((IconKind::Trait, id)),
        NavTarget::Augment(id) => Some((IconKind::Augment, id)),
        NavTarget::Page(_) | NavTarget::Comp(_) | NavTarget::CompOnPage(_) | NavTarget::CompsFiltered(_) | NavTarget::OnPage(_) | NavTarget::Player { .. } | NavTarget::AskAi(_) | NavTarget::SetStatsFilter(_) | NavTarget::OpenBuilder | NavTarget::OpenAccountSettings => None,
    }
}

fn attach(el: Stateful<Div>, kind: IconKind, id: &str, hint: Option<SharedString>) -> Stateful<Div> {
    let id = id.to_string();
    el.tooltip_show_delay(SHOW_DELAY).tooltip(move |window, cx| {
        let card: AnyView = cx.new(|_| EntityCard { kind, id: id.clone(), hint: hint.clone() }).into();
        // The pinned window is smaller than a card: its cards are drawn outside it.
        if crate::pinned_comps_window::nav_suppressed(window, cx) { crate::pinned_comps_window::show_card_beyond_window(card, window, cx) } else { card }
    })
}

impl Render for EntityCard {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let shell = v_flex()
            .w(px(CARD_W))
            .gap(px(8.))
            .p(px(12.))
            .rounded(px(radius::LG))
            .border_1()
            .border_color(tk.border)
            .bg(tk.surface_raised)
            .text_size(px(text_size::caption()))
            .text_color(tk.text);
        let Some(snapshot) = cx.try_global::<CurrentSnapshot>().map(|s| s.0.clone()) else {
            return shell.child("Chưa có dữ liệu");
        };
        let body = entity_card_body(&snapshot, self.kind, &self.id, cx);
        shell.children(body).children(self.hint.clone().map(|h| div().text_size(px(text_size::micro())).text_color(tk.text_secondary).child(h)))
    }
}

/// The card's content for an entity (also the top of its detail modal).
pub(crate) fn entity_card_body(snapshot: &MetaSnapshot, kind: IconKind, id: &str, cx: &App) -> Vec<AnyElement> {
    match kind {
        IconKind::Champion => champion_body(snapshot, id, cx),
        IconKind::Item => item_body(snapshot, id, cx),
        IconKind::Trait => trait_body(snapshot, id, cx),
        IconKind::Augment => augment_body(snapshot, id, cx),
    }
}

fn title(name: String, cx: &App) -> Div {
    div().text_size(px(text_size::headline())).font_weight(FontWeight::BOLD).text_color(tokens(cx).text).child(name)
}

fn muted(text: impl Into<SharedString>, cx: &App) -> Div {
    div().text_size(px(text_size::micro())).text_color(tokens(cx).text_secondary).child(text.into())
}

/// Multi-line plain text (each `\n` starts a new line); empty text yields no element.
fn paragraph(text: &str, cx: &App) -> Option<Div> {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    (!lines.is_empty()).then(|| v_flex().gap(px(2.)).text_color(tokens(cx).text).children(lines.into_iter().map(|l| div().child(l.to_string()))))
}

fn divider(cx: &App) -> Div {
    div().h(px(1.)).w_full().bg(tokens(cx).divider)
}

/// Icon + name pairs wrapped in a row.
fn icon_name_row(snapshot: &MetaSnapshot, kind: IconKind, ids: &[String], size: f32, cx: &App) -> Div {
    let name = |id: &str| match kind {
        IconKind::Champion => snapshot.unit_name(id),
        IconKind::Item => snapshot.item_name(id),
        IconKind::Trait => snapshot.trait_name(id),
        IconKind::Augment => snapshot.augment_name(id),
    };
    h_flex().flex_wrap().items_center().gap_x(px(10.)).gap_y(px(4.)).children(ids.iter().map(|id| {
        h_flex().flex_none().items_center().gap(px(5.)).child(game_icon(snapshot, kind, id, size, cx)).child(name(id))
    }))
}

fn icon_row(snapshot: &MetaSnapshot, kind: IconKind, ids: &[String], size: f32, cx: &App) -> Div {
    h_flex().flex_wrap().gap(px(4.)).children(ids.iter().map(|id| game_icon(snapshot, kind, id, size, cx)))
}

/// "Hạng TB 4.21 · Top 4 55% · Chọn 12% · 35k trận".
fn meta_line(stats: &CompStats, play_rate: f64) -> String {
    format!("Hạng TB {} · Top 4 {} · Tỉ lệ chọn {} · {} trận", avg_place(stats.avg_place), pct(stats.top4), pct(play_rate), fmt_games(stats.games))
}

pub(crate) fn base_stat_cells(s: &UnitBaseStats) -> Vec<(&'static str, String)> {
    let crit = if s.crit_chance <= 1. { pct(s.crit_chance) } else { format!("{:.0}%", s.crit_chance) };
    let mut cells = vec![
        ("Máu", format!("{:.0}", s.hp)),
        ("SMCK", format!("{:.0}", s.damage)),
        ("Giáp", format!("{:.0}", s.armor)),
        ("Kháng phép", format!("{:.0}", s.magic_resist)),
        ("Tốc đánh", format!("{:.2}", s.attack_speed)),
        ("Tầm", format!("{:.0}", s.range)),
    ];
    if s.mana > 0. {
        cells.push(("Năng lượng", format!("{:.0}/{:.0}", s.initial_mana, s.mana)));
    }
    cells.push(("Chí mạng", crit));
    cells
}

/// "Cần mở khóa" box: required level + the condition lines (set mechanic).
pub(crate) fn unlock_block(unlock: &tft_core::meta_snapshot::UnitUnlock, cx: &App) -> Div {
    let tk = tokens(cx);
    let gold: Hsla = rgb(0xf0c040).into();
    let head = match unlock.level_required {
        Some(level) => format!("Cần mở khóa · từ cấp {level}"),
        None => "Cần mở khóa".to_string(),
    };
    v_flex()
        .gap(px(3.))
        .p(px(8.))
        .rounded(px(radius::MD))
        .border_1()
        .border_color(gold.opacity(0.5))
        .bg(gold.opacity(0.08))
        .child(
            h_flex()
                .gap(px(6.))
                .items_center()
                .text_color(gold)
                .font_weight(FontWeight::SEMIBOLD)
                .child(crate::ui::ui_button::button_icon("lock", 13.))
                .child(head),
        )
        .children(unlock.conditions.iter().map(|c| div().text_color(tk.text).child(c.clone())))
}

fn champion_body(snapshot: &MetaSnapshot, id: &str, cx: &App) -> Vec<AnyElement> {
    let tk = tokens(cx);
    let mut out: Vec<AnyElement> = Vec::new();
    let unit = snapshot.units.get(id);
    let cost = snapshot.unit_cost(id);
    let sub = match unit.map(|u| u.role.as_str()).filter(|r| !r.is_empty()) {
        Some(role) => format!("{cost} vàng · {role}"),
        None => format!("{cost} vàng"),
    };
    out.push(
        h_flex()
            .items_center()
            .gap(px(10.))
            .child(game_icon(snapshot, IconKind::Champion, id, 48., cx))
            .child(v_flex().gap(px(2.)).child(title(snapshot.unit_name(id), cx)).child(div().text_color(cost_color(cost)).font_weight(FontWeight::SEMIBOLD).child(sub)))
            .into_any_element(),
    );
    let Some(unit) = unit else { return out };
    if !unit.traits.is_empty() {
        out.push(icon_name_row(snapshot, IconKind::Trait, &unit.traits, 18., cx).into_any_element());
    }
    if let Some(unlock) = &unit.unlock {
        out.push(unlock_block(unlock, cx).into_any_element());
    }
    if let Some(ability) = &unit.ability {
        let mut block = v_flex().gap(px(3.)).child(divider(cx));
        if !ability.name.is_empty() {
            block = block.child(div().font_weight(FontWeight::SEMIBOLD).text_color(tk.accent_text).child(ability.name.clone()));
        }
        block = block.children(paragraph(&ability.desc, cx));
        if !ability.footer.is_empty() {
            // Legend-only footer rows (no numbers, e.g. "Sát Thương SMPT") add nothing: skip them.
            let lines = ability.footer.iter().filter(|l| l.chars().any(|c| c.is_ascii_digit()));
            block = block.child(v_flex().gap(px(1.)).text_color(tk.text_secondary).children(lines.map(|l| div().child(l.clone()))));
        }
        out.push(block.into_any_element());
    }
    if let Some(stats) = &unit.stats {
        let grid = h_flex().flex_wrap().gap_x(px(6.)).gap_y(px(4.)).children(base_stat_cells(stats).into_iter().map(|(label, value)| {
            v_flex().flex_none().w(px(96.)).child(muted(label, cx)).child(div().font_weight(FontWeight::SEMIBOLD).child(value))
        }));
        out.push(v_flex().gap(px(4.)).child(divider(cx)).child(grid).into_any_element());
    }
    if let Some(stat) = snapshot.unit_stats.iter().find(|s| s.id == id) {
        out.push(muted(meta_line(&stat.stats, stat.play_rate), cx).into_any_element());
    }
    if !unit.best_items.is_empty() {
        let items: Vec<String> = unit.best_items.iter().take(3).cloned().collect();
        out.push(h_flex().items_center().gap(px(6.)).child(muted("Trang bị hay dùng", cx)).child(icon_row(snapshot, IconKind::Item, &items, 24., cx)).into_any_element());
    }
    out
}

fn item_body(snapshot: &MetaSnapshot, id: &str, cx: &App) -> Vec<AnyElement> {
    let tk = tokens(cx);
    let mut out: Vec<AnyElement> = Vec::new();
    out.push(
        h_flex().items_center().gap(px(8.)).child(game_icon(snapshot, IconKind::Item, id, 36., cx)).child(title(snapshot.item_name(id), cx)).into_any_element(),
    );
    let Some(item) = snapshot.items.get(id) else { return out };
    if !item.stat_line.is_empty() {
        out.push(div().font_weight(FontWeight::SEMIBOLD).text_color(tk.accent_text).child(item.stat_line.clone()).into_any_element());
    }
    out.extend(paragraph(&item.desc, cx).map(IntoElement::into_any_element));
    if item.recipe.len() == 2 {
        out.push(v_flex().gap(px(4.)).child(muted("Công thức", cx)).child(icon_name_row(snapshot, IconKind::Item, &item.recipe, 22., cx)).into_any_element());
    } else if item.kind == ItemKind::Component {
        let mut into: Vec<(String, &str)> = snapshot
            .items
            .iter()
            .filter(|(_, i)| i.kind == ItemKind::Completed && i.recipe.iter().any(|r| r == id))
            .map(|(k, i)| (i.name.clone(), k.as_str()))
            .collect();
        into.sort();
        let ids: Vec<String> = into.into_iter().take(MAX_BUILDS_INTO).map(|(_, k)| k.to_string()).collect();
        if !ids.is_empty() {
            out.push(v_flex().gap(px(4.)).child(muted("Ghép thành", cx)).child(icon_row(snapshot, IconKind::Item, &ids, 24., cx)).into_any_element());
        }
    }
    if let Some(stat) = snapshot.item_stats.iter().find(|s| s.id == id) {
        out.push(muted(meta_line(&stat.stats, stat.play_rate), cx).into_any_element());
    }
    out
}

fn trait_body(snapshot: &MetaSnapshot, id: &str, cx: &App) -> Vec<AnyElement> {
    let tk = tokens(cx);
    let mut out: Vec<AnyElement> = Vec::new();
    out.push(
        h_flex().items_center().gap(px(8.)).child(game_icon(snapshot, IconKind::Trait, id, 32., cx)).child(title(snapshot.trait_name(id), cx)).into_any_element(),
    );
    let Some(info) = snapshot.traits.get(id) else { return out };
    out.extend(paragraph(&info.desc, cx).map(IntoElement::into_any_element));
    if !info.effects.is_empty() {
        out.push(
            v_flex()
                .gap(px(3.))
                .child(divider(cx))
                .children(info.effects.iter().map(|(count, text)| {
                    h_flex()
                        .items_start()
                        .gap(px(8.))
                        .child(div().flex_none().w(px(22.)).font_weight(FontWeight::BOLD).text_color(tk.accent_text).child(count.to_string()))
                        // min_w_0 lets the text wrap inside the card instead of overflowing it.
                        .child(div().flex_1().min_w_0().child(text.clone()))
                }))
                .into_any_element(),
        );
    } else if !info.breakpoints.is_empty() {
        let list = info.breakpoints.iter().map(u32::to_string).collect::<Vec<_>>().join(" / ");
        out.push(muted(format!("Mốc: {list}"), cx).into_any_element());
    }
    let mut units: Vec<(&u8, &str, &str)> =
        snapshot.units.iter().filter(|(_, u)| u.traits.iter().any(|t| t == id) && (1..=10).contains(&u.cost)).map(|(k, u)| (&u.cost, u.name.as_str(), k.as_str())).collect();
    // Same champion can exist under several asset ids: keep one per name, cheapest first.
    units.sort();
    units.dedup_by(|a, b| a.1 == b.1);
    let ids: Vec<String> = units.into_iter().take(MAX_TRAIT_UNITS).map(|(_, _, k)| k.to_string()).collect();
    if !ids.is_empty() {
        out.push(v_flex().gap(px(4.)).child(divider(cx)).child(icon_row(snapshot, IconKind::Champion, &ids, 30., cx)).into_any_element());
    }
    out
}

/// "Bạc / Vàng / Lăng Kính" from MetaTFT's rarity token; unknown tokens are shown as-is.
fn rarity_label(raw: &str) -> String {
    let lower = raw.to_lowercase();
    for (needle, label) in [("silver", "Bạc"), ("gold", "Vàng"), ("prismatic", "Lăng Kính")] {
        if lower.contains(needle) {
            return label.to_string();
        }
    }
    raw.to_string()
}

fn augment_body(snapshot: &MetaSnapshot, id: &str, cx: &App) -> Vec<AnyElement> {
    let mut out: Vec<AnyElement> = Vec::new();
    let info = snapshot.augments.get(id);
    let tier = snapshot.augment_tiers.iter().find(|t| t.augments.iter().any(|a| a == id));
    let rarity = info.map(|a| rarity_label(&a.rarity)).filter(|r| !r.is_empty());
    out.push(
        h_flex()
            .items_center()
            .gap(px(10.))
            .child(game_icon(snapshot, IconKind::Augment, id, 40., cx))
            .child(
                v_flex()
                    .gap(px(2.))
                    .child(title(snapshot.augment_name(id), cx))
                    .child(
                        h_flex()
                            .gap(px(8.))
                            .children(rarity.map(|r| muted(r, cx)))
                            .children(tier.map(|t| div().font_weight(FontWeight::BOLD).text_color(grade_color(t.label.chars().next().unwrap_or('?'))).child(format!("Bậc {}", t.label)))),
                    ),
            )
            .into_any_element(),
    );
    if let Some(info) = info {
        out.extend(paragraph(&info.desc, cx).map(IntoElement::into_any_element));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{entity_of, rarity_label};
    use crate::app_navigation::{NavTarget, Page};
    use crate::game_icons::IconKind;

    #[test]
    fn nav_targets_map_to_cards() {
        assert_eq!(entity_of(&NavTarget::Unit("DA_Thresh19".into())), Some((IconKind::Champion, "DA_Thresh19")));
        assert_eq!(entity_of(&NavTarget::Augment("DA_TheDrop".into())), Some((IconKind::Augment, "DA_TheDrop")));
        assert_eq!(entity_of(&NavTarget::Page(Page::Comps)), None);
        assert_eq!(entity_of(&NavTarget::Comp("c1".into())), None);
    }

    #[test]
    fn rarity_labels() {
        assert_eq!(rarity_label("kSilver"), "Bạc");
        assert_eq!(rarity_label("kPrismatic"), "Lăng Kính");
        assert_eq!(rarity_label("weird"), "weird");
    }
}

/// Dev aid for screenshots without a mouse: `TFT_CARD_PREVIEW=champion:DA_Jhin19,item:DA_InfinityEdge`
/// draws those cards in the top-left corner (kinds: champion, item, trait, augment).
pub fn preview_cards_from_env(cx: &mut App) -> Option<AnyElement> {
    let spec = std::env::var("TFT_CARD_PREVIEW").ok()?;
    let cards: Vec<AnyElement> = spec
        .split(',')
        .filter_map(|part| {
            let (kind, id) = part.trim().split_once(':')?;
            let kind = match kind {
                "champion" => IconKind::Champion,
                "item" => IconKind::Item,
                "trait" => IconKind::Trait,
                "augment" => IconKind::Augment,
                _ => return None,
            };
            Some(cx.new(|_| EntityCard { kind, id: id.to_string(), hint: None }).into_any_element())
        })
        .collect();
    Some(div().absolute().top(px(56.)).left(px(220.)).flex().gap(px(12.)).items_start().children(cards).into_any_element())
}
