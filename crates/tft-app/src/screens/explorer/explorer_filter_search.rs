//! The filter search box's dropdown: units, traits, items and levels in one list (accent
//! insensitive). A narrow search also offers ready-made variants ("2 sao trở lên", "đủ 3 đồ",
//! "không có", every trait breakpoint), like MetaTFT's box. Picking a row adds it to the query.

use super::super::ExplorerScreen;
use crate::comp_view_parts::trait_unit_count;
use crate::design_tokens::{radius, text_size, tokens};
use crate::game_icons::{IconKind, game_icon};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use tft_core::meta_snapshot::{ItemKind, MetaSnapshot};
use tft_core::metatft_explorer_query::{ItemCond, TraitCond, UnitCond};
use tft_core::text_search::SearchKey;

/// Player levels the query can ask for.
pub const LEVELS: std::ops::RangeInclusive<u8> = 5..=10;
/// Rows shown at once; typing narrows the list.
const MAX_SHOWN: usize = 80;
/// Variants are listed once the search is down to this many entries.
const MAX_WITH_VARIANTS: usize = 6;

#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    Unit(UnitCond),
    Item(ItemCond),
    Trait(TraitCond),
    Level(u8),
}

/// One row of the dropdown.
#[derive(Clone)]
pub struct Cand {
    pub pick: Pick,
    name: String,
    /// What makes a variant different ("2 sao trở lên").
    note: String,
}

impl Cand {
    fn new(pick: Pick, name: &str, note: impl Into<String>) -> Self {
        Self { pick, name: name.to_string(), note: note.into() }
    }

    fn icon(&self) -> Option<(IconKind, &str)> {
        match &self.pick {
            Pick::Unit(u) => Some((IconKind::Champion, &u.id)),
            Pick::Item(i) => Some((IconKind::Item, &i.item)),
            Pick::Trait(t) => Some((IconKind::Trait, &t.id)),
            Pick::Level(_) => None,
        }
    }

    /// The same thing with the usual extra conditions.
    fn variants(&self, snapshot: &MetaSnapshot) -> Vec<Cand> {
        let like = |pick: Pick, note: String| Cand::new(pick, &self.name, note);
        match &self.pick {
            Pick::Unit(u) => vec![
                like(Pick::Unit(UnitCond { items: Some(3), ..u.clone() }), "đủ 3 đồ".into()),
                like(Pick::Unit(UnitCond { min_star: 2, ..u.clone() }), "2 sao trở lên".into()),
                like(Pick::Unit(UnitCond { min_star: 3, ..u.clone() }), "3 sao".into()),
                like(Pick::Unit(UnitCond { excluded: true, ..u.clone() }), "không có".into()),
            ],
            Pick::Item(i) => vec![like(Pick::Item(ItemCond { excluded: true, ..i.clone() }), "không có".into())],
            Pick::Trait(t) => (t.min_tier + 1..=t.max_tier)
                .map(|tier| like(Pick::Trait(TraitCond { min_tier: tier, ..t.clone() }), format!("{} tướng trở lên", trait_unit_count(snapshot, &t.id, tier))))
                .chain([like(Pick::Trait(TraitCond { excluded: true, ..t.clone() }), "không có".into())])
                .collect(),
            Pick::Level(_) => Vec::new(),
        }
    }
}

#[derive(Default)]
pub struct FilterSearch {
    pub open: bool,
    /// Normalized search text.
    pub query: String,
    cands: Vec<(SearchKey, Cand)>,
}

impl FilterSearch {
    /// Rebuilds the entries for a new snapshot.
    pub fn set_snapshot(&mut self, snapshot: &MetaSnapshot) {
        let units = snapshot.champion_pool().into_iter().map(|(id, u)| Cand::new(Pick::Unit(UnitCond::new(id, 1)), &u.name, ""));
        let mut traits: Vec<_> = snapshot.traits.iter().filter(|(_, t)| !t.breakpoints.is_empty()).collect();
        traits.sort_by(|a, b| a.1.name.cmp(&b.1.name));
        let traits = traits.into_iter().map(|(id, t)| {
            Cand::new(Pick::Trait(TraitCond { id: id.clone(), min_tier: 1, max_tier: t.breakpoints.len() as u8, excluded: false }), &t.name, "")
        });
        let items = [ItemKind::Completed, ItemKind::Emblem, ItemKind::Radiant, ItemKind::Artifact, ItemKind::Component]
            .into_iter()
            .flat_map(|kind| snapshot.items_of_kind(kind))
            .map(|id| Cand::new(Pick::Item(ItemCond { item: id.to_string(), on_unit: None, count: 1, excluded: false }), &snapshot.item_name(id), ""));
        let levels = LEVELS.map(|l| Cand::new(Pick::Level(l), &format!("Cấp {l}"), "cấp người chơi"));
        self.cands = units.chain(traits).chain(items).chain(levels).map(|c| (SearchKey::new([c.name.as_str()]), c)).collect();
    }

    /// What the dropdown lists; Enter picks the first row.
    pub fn matches(&self, snapshot: &MetaSnapshot) -> Vec<Cand> {
        let found: Vec<&Cand> = self.cands.iter().filter(|(key, _)| key.matches(&self.query)).map(|(_, c)| c).take(MAX_SHOWN).collect();
        let with_variants = !self.query.is_empty() && found.len() <= MAX_WITH_VARIANTS;
        let variants: Vec<Cand> = if with_variants { found.iter().flat_map(|c| c.variants(snapshot)).collect() } else { Vec::new() };
        found.into_iter().cloned().chain(variants).collect()
    }
}

impl ExplorerScreen {
    /// Overlay under the search box. It blocks the mouse, so the wheel scrolls the list only.
    pub(crate) fn render_search_popup(&self, snapshot: &MetaSnapshot, cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        let found = self.filter_search.matches(snapshot);
        let empty = found.is_empty();
        let rows: Vec<_> = found.into_iter().enumerate().map(|(i, cand)| self.render_cand(i, cand, snapshot, cx)).collect();
        v_flex()
            .id("explorer-search-popup")
            .absolute()
            .top(px(38.))
            .left_0()
            .w_full()
            .max_h(px(420.))
            .overflow_y_scroll()
            .occlude()
            .p(px(4.))
            .rounded(px(radius::MD))
            .border_1()
            .border_color(tk.border_strong)
            .bg(tk.surface_raised)
            .shadow_lg()
            .children(rows)
            .when(empty, |d| d.child(div().p(px(10.)).text_color(tk.text_secondary).child("Không có tướng, tộc hệ hay trang bị nào khớp.")))
    }

    fn render_cand(&self, index: usize, cand: Cand, snapshot: &MetaSnapshot, cx: &mut Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        let icon = cand.icon().map(|(kind, id)| game_icon(snapshot, kind, id, 28., cx));
        h_flex()
            .id(("explorer-cand", index))
            .flex_none()
            .items_center()
            .gap(px(8.))
            .h(px(38.))
            .px(px(8.))
            .rounded(px(radius::MD))
            .cursor_pointer()
            // The first row is what Enter picks.
            .when(index == 0 && !self.filter_search.query.is_empty(), |d| d.bg(tk.fill_secondary))
            .hover(|s| s.bg(tk.hover))
            .text_size(px(text_size::body()))
            .child(h_flex().flex_none().w(px(28.)).justify_center().children(icon))
            .child(cand.name.clone())
            .child(div().text_size(px(text_size::caption())).text_color(tk.text_secondary).child(cand.note.clone()))
            // Mouse-down, not click: the box's mouse-down-out closes the list on the same press.
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.pick(cand.pick.clone(), window, cx);
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::{FilterSearch, Pick};
    use std::collections::HashMap;
    use tft_core::meta_snapshot::{MetaSnapshot, TraitInfo, UnitInfo};

    fn search(query: &str) -> Vec<(String, String, Pick)> {
        let unit = |name: &str| UnitInfo { name: name.into(), cost: 1, traits: vec!["M".into()], ..Default::default() };
        let snapshot = MetaSnapshot {
            units: HashMap::from([("D".into(), unit("Dr. Mundo")), ("V".into(), unit("Vi"))]),
            traits: HashMap::from([("M".into(), TraitInfo { name: "Quản Lý".into(), breakpoints: vec![2, 3], ..Default::default() })]),
            ..Default::default()
        };
        let mut s = FilterSearch { query: query.into(), ..Default::default() };
        s.set_snapshot(&snapshot);
        s.matches(&snapshot).into_iter().map(|c| (c.name, c.note, c.pick)).collect()
    }

    #[test]
    fn empty_search_lists_everything_without_variants() {
        assert_eq!(search("").len(), 2 + 1 + 6, "units, trait, levels");
    }

    #[test]
    fn narrow_search_puts_the_plain_entry_first_then_its_variants() {
        let found = search("mundo");
        assert_eq!(found[0].1, "");
        let notes: Vec<_> = found[1..].iter().map(|c| c.1.as_str()).collect();
        assert_eq!(notes, ["đủ 3 đồ", "2 sao trở lên", "3 sao", "không có"]);
        let Pick::Unit(excluded) = &found[4].2 else { panic!() };
        assert!(excluded.excluded);
        let traits: Vec<_> = search("quan ly").into_iter().map(|c| c.1).collect();
        assert_eq!(traits, ["", "3 tướng trở lên", "không có"]);
    }
}
