//! Suggestions of the "Đội hình" search box (MetaTFT parity): as the owner types, comps and the
//! entities the meta comps use (champions, traits, items, item components, augments) whose name
//! starts with a typed word are listed with the number of comps each one matches. Pure: the UI
//! builds an `EntityIndex` once per snapshot / loaded details and asks `suggest_*` per keystroke.

use crate::comp_filter_facts::CompFacts;
use crate::comp_quick_filter::CompQuickFilter;
use crate::meta_snapshot::{MetaComp, MetaSnapshot};
use crate::text_search::normalize;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EntityKind {
    Unit,
    Trait,
    /// Any item that is not a component (matches `CompFacts::items`).
    Item,
    /// Item component (matches the comp's component priority).
    Component,
    Augment,
}

/// Dropdown section of an entry (items and components share "Trang bị").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Comp,
    Unit,
    Trait,
    Item,
    Augment,
}

impl Section {
    pub fn label(self) -> &'static str {
        match self {
            Section::Comp => "Đội hình",
            Section::Unit => "Tướng",
            Section::Trait => "Tộc/Hệ",
            Section::Item => "Trang bị",
            Section::Augment => "Lõi",
        }
    }
}

impl EntityKind {
    pub fn section(self) -> Section {
        match self {
            EntityKind::Unit => Section::Unit,
            EntityKind::Trait => Section::Trait,
            EntityKind::Item | EntityKind::Component => Section::Item,
            EntityKind::Augment => Section::Augment,
        }
    }

    fn list(self, filter: &CompQuickFilter) -> &Vec<String> {
        match self {
            EntityKind::Unit => &filter.units,
            EntityKind::Trait => &filter.traits,
            EntityKind::Item => &filter.items,
            EntityKind::Component => &filter.components,
            EntityKind::Augment => &filter.augments,
        }
    }

    fn list_mut(self, filter: &mut CompQuickFilter) -> &mut Vec<String> {
        match self {
            EntityKind::Unit => &mut filter.units,
            EntityKind::Trait => &mut filter.traits,
            EntityKind::Item => &mut filter.items,
            EntityKind::Component => &mut filter.components,
            EntityKind::Augment => &mut filter.augments,
        }
    }

    /// Adds `id` to the matching list of `filter` (no-op when it is already there).
    pub fn add_to(self, filter: &mut CompQuickFilter, id: &str) {
        if !self.is_in(filter, id) {
            self.list_mut(filter).push(id.to_string());
        }
    }

    pub fn remove_from(self, filter: &mut CompQuickFilter, id: &str) {
        self.list_mut(filter).retain(|x| x != id);
    }

    pub fn is_in(self, filter: &CompQuickFilter, id: &str) -> bool {
        self.list(filter).iter().any(|x| x == id)
    }

    /// Removes the entity chip shown last (augments, items, traits, units, components); false when none.
    pub fn pop_last(filter: &mut CompQuickFilter) -> bool {
        filter.augments.pop().is_some() || filter.items.pop().is_some() || filter.traits.pop().is_some() || filter.units.pop().is_some() || filter.components.pop().is_some()
    }
}

/// One searchable entity and the indices (into `snapshot.comps`) of the comps that use it.
#[derive(Debug, Clone)]
pub struct EntityEntry {
    pub kind: EntityKind,
    pub id: String,
    pub name: String,
    pub(crate) key: String,
    pub(crate) comps: Vec<usize>,
}

pub type EntityIndex = Vec<EntityEntry>;

/// Entities the meta comps use. `facts_of` gives a comp's items and augments (`None` = the comp
/// adds neither).
pub fn build_entity_index<'a>(snapshot: &MetaSnapshot, facts_of: impl Fn(&MetaComp) -> Option<&'a CompFacts>) -> EntityIndex {
    let mut slots: HashMap<(EntityKind, String), usize> = HashMap::new();
    let mut index: EntityIndex = Vec::new();
    for (ci, comp) in snapshot.comps.iter().enumerate() {
        let mut add = |kind: EntityKind, id: &str| {
            let slot = *slots.entry((kind, id.to_string())).or_insert_with(|| {
                let name = match kind {
                    EntityKind::Unit => snapshot.unit_name(id),
                    EntityKind::Trait => snapshot.trait_name(id),
                    EntityKind::Item | EntityKind::Component => snapshot.item_name(id),
                    EntityKind::Augment => snapshot.augment_name(id),
                };
                index.push(EntityEntry { kind, id: id.to_string(), key: normalize(&name), name, comps: Vec::new() });
                index.len() - 1
            });
            if index[slot].comps.last() != Some(&ci) {
                index[slot].comps.push(ci);
            }
        };
        for u in &comp.units {
            add(EntityKind::Unit, u);
        }
        for (t, tier) in &comp.traits {
            if *tier > 0 {
                add(EntityKind::Trait, t);
            }
        }
        for (id, _) in snapshot.component_priority(comp) {
            add(EntityKind::Component, &id);
        }
        if let Some(facts) = facts_of(comp) {
            facts.items.iter().for_each(|i| add(EntityKind::Item, i));
            facts.augments.iter().for_each(|a| add(EntityKind::Augment, a));
        }
    }
    index
}

/// 0 = the name starts with `query`, 1 = a later word starts with it, `None` = no match. Both
/// arguments are `normalize`d; the query may hold several words ("vo cuc").
pub fn prefix_rank(key: &str, query: &str) -> Option<u8> {
    if query.is_empty() {
        return None;
    }
    if key.starts_with(query) {
        Some(0)
    } else if key.match_indices(query).any(|(i, _)| key[..i].ends_with(' ')) {
        Some(1)
    } else {
        None
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntitySuggestion {
    pub kind: EntityKind,
    pub id: String,
    pub name: String,
    /// Comps (of the `allowed` ones) that match this entity.
    pub comps: usize,
}

fn section_pos(s: Section) -> usize {
    [Section::Comp, Section::Unit, Section::Trait, Section::Item, Section::Augment].iter().position(|x| *x == s).unwrap_or(0)
}

/// Up to `per_section` suggestions per entity section, in section order. `query` is normalized;
/// `allowed[i]` says whether comp `i` passes the current quick filter (a count of 0 hides the
/// entry); `excluded` hides entities that are already filter chips. Within a section a name start
/// beats a later-word match, then more comps, then name.
pub fn suggest_entities(index: &EntityIndex, query: &str, allowed: &[bool], per_section: usize, excluded: impl Fn(EntityKind, &str) -> bool) -> Vec<EntitySuggestion> {
    let mut found: Vec<(Section, u8, EntitySuggestion)> = index
        .iter()
        .filter_map(|e| {
            let rank = prefix_rank(&e.key, query)?;
            if excluded(e.kind, &e.id) {
                return None;
            }
            let comps = e.comps.iter().filter(|&&i| allowed.get(i).copied().unwrap_or(false)).count();
            (comps > 0).then(|| (e.kind.section(), rank, EntitySuggestion { kind: e.kind, id: e.id.clone(), name: e.name.clone(), comps }))
        })
        .collect();
    found.sort_by(|a, b| {
        section_pos(a.0).cmp(&section_pos(b.0)).then(a.1.cmp(&b.1)).then(b.2.comps.cmp(&a.2.comps)).then_with(|| a.2.name.cmp(&b.2.name)).then_with(|| a.2.id.cmp(&b.2.id))
    });
    let mut taken: HashMap<usize, usize> = HashMap::new();
    found
        .into_iter()
        .filter(|(s, _, _)| {
            let n = taken.entry(section_pos(*s)).or_default();
            *n += 1;
            *n <= per_section
        })
        .map(|(_, _, s)| s)
        .collect()
}

/// Indices (into `snapshot.comps`) of up to `limit` comps whose title has a word starting with
/// `query`: name-start matches first, then snapshot order (best average place first).
pub fn suggest_comps(snapshot: &MetaSnapshot, query: &str, limit: usize) -> Vec<usize> {
    let mut ranked: Vec<(u8, usize)> = snapshot.comps.iter().enumerate().filter_map(|(i, c)| prefix_rank(&normalize(&c.title), query).map(|r| (r, i))).collect();
    ranked.sort_by_key(|&(r, i)| (r, i));
    ranked.into_iter().take(limit).map(|(_, i)| i).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meta_snapshot::{AugmentInfo, CarryBuild, ItemInfo, ItemKind, TraitInfo, UnitInfo};

    fn snapshot() -> MetaSnapshot {
        let mut s = MetaSnapshot::default();
        s.units.insert("U_Ashe".into(), UnitInfo { name: "Ashe".into(), cost: 4, ..Default::default() });
        s.units.insert("U_Jinx".into(), UnitInfo { name: "Jinx".into(), cost: 3, ..Default::default() });
        s.traits.insert("T_Jug".into(), TraitInfo { name: "Dũng Sĩ".into(), ..Default::default() });
        s.items.insert("I_BF".into(), ItemInfo { name: "Kiếm B.F.".into(), kind: ItemKind::Component, ..Default::default() });
        s.items.insert("I_Rod".into(), ItemInfo { name: "Gậy Quá Khổ".into(), kind: ItemKind::Component, ..Default::default() });
        s.items.insert("I_IE".into(), ItemInfo { name: "Vô Cực Kiếm".into(), kind: ItemKind::Completed, recipe: vec!["I_BF".into(), "I_Rod".into()], ..Default::default() });
        s.augments.insert("A_Ahri".into(), AugmentInfo { name: "Ánh Hồng".into(), ..Default::default() });
        let comp = |id: &str, title: &str, units: &[&str], items: &[&str]| MetaComp {
            id: id.into(),
            title: title.into(),
            units: units.iter().map(|u| u.to_string()).collect(),
            traits: vec![("T_Jug".into(), 2)],
            carries: vec![CarryBuild { unit: units[0].into(), items: items.iter().map(|i| i.to_string()).collect(), avg_place: 4.0 }],
            ..Default::default()
        };
        s.comps.push(comp("1", "Ashe Dũng Sĩ", &["U_Ashe"], &["I_IE"]));
        s.comps.push(comp("2", "Dũng Sĩ Jinx", &["U_Jinx", "U_Ashe"], &[]));
        s
    }

    fn index(s: &MetaSnapshot) -> EntityIndex {
        let facts = CompFacts { items: ["I_IE".to_string()].into(), augments: ["A_Ahri".to_string()].into() };
        build_entity_index(s, |c| (c.id == "1").then_some(&facts))
    }

    #[test]
    fn prefix_matches_name_start_or_later_word_accent_insensitively() {
        assert_eq!(prefix_rank("vo cuc kiem", "vo"), Some(0));
        assert_eq!(prefix_rank("vo cuc kiem", "cuc"), Some(1));
        assert_eq!(prefix_rank("vo cuc kiem", "cuc k"), Some(1));
        assert_eq!(prefix_rank("vo cuc kiem", "uc"), None);
        assert_eq!(prefix_rank("vo cuc kiem", ""), None);
    }

    #[test]
    fn entities_are_grouped_and_counted_over_allowed_comps() {
        let s = snapshot();
        let idx = index(&s);
        let r = suggest_entities(&idx, "a", &[true, true], 5, |_, _| false);
        let got: Vec<_> = r.iter().map(|x| (x.kind, x.name.as_str(), x.comps)).collect();
        assert_eq!(got, [(EntityKind::Unit, "Ashe", 2), (EntityKind::Augment, "Ánh Hồng", 1)]);
        // Only comp 2 passes the quick filter: Ashe still matches it, the augment (comp 1) hides.
        let r = suggest_entities(&idx, "a", &[false, true], 5, |_, _| false);
        assert_eq!(r.len(), 1);
        assert_eq!((r[0].name.as_str(), r[0].comps), ("Ashe", 1));
    }

    #[test]
    fn items_and_components_share_a_section_and_split_by_kind() {
        let s = snapshot();
        let idx = index(&s);
        let r = suggest_entities(&idx, "kiem", &[true, true], 5, |_, _| false);
        assert_eq!(r.iter().map(|x| x.kind).collect::<Vec<_>>(), [EntityKind::Component, EntityKind::Item]);
        let r = suggest_entities(&idx, "vo", &[true, true], 5, |_, _| false);
        assert_eq!(r.iter().map(|x| x.kind).collect::<Vec<_>>(), [EntityKind::Item]);
        assert_eq!(EntityKind::Component.section(), EntityKind::Item.section());
    }

    #[test]
    fn excluded_and_per_section_limit_apply() {
        let s = snapshot();
        let idx = index(&s);
        assert!(suggest_entities(&idx, "", &[true, true], 5, |_, _| false).is_empty());
        let r = suggest_entities(&idx, "j", &[true, true], 1, |_, _| false);
        assert_eq!(r.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["Jinx"]);
        let r = suggest_entities(&idx, "a", &[true, true], 5, |k, _| k == EntityKind::Unit);
        assert!(r.iter().all(|x| x.kind != EntityKind::Unit));
        let one = suggest_entities(&idx, "d", &[true, true], 1, |_, _| false);
        assert_eq!(one.len(), 1);
    }

    #[test]
    fn comp_titles_match_by_word_start() {
        let s = snapshot();
        assert_eq!(suggest_comps(&s, "ash", 5), [0]);
        assert_eq!(suggest_comps(&s, "dung", 5), [1, 0]);
        assert_eq!(suggest_comps(&s, "jinx", 5), [1]);
        assert_eq!(suggest_comps(&s, "dung", 1), [1]);
        assert!(suggest_comps(&s, "zzz", 5).is_empty());
    }

    #[test]
    fn add_and_pop_chips() {
        let mut f = CompQuickFilter::default();
        EntityKind::Unit.add_to(&mut f, "U");
        EntityKind::Unit.add_to(&mut f, "U");
        EntityKind::Augment.add_to(&mut f, "A");
        EntityKind::Trait.add_to(&mut f, "T");
        EntityKind::Trait.remove_from(&mut f, "T");
        assert!(f.traits.is_empty());
        assert!(EntityKind::Unit.is_in(&f, "U") && f.units.len() == 1);
        assert!(EntityKind::pop_last(&mut f));
        assert!(f.augments.is_empty() && !f.units.is_empty());
        assert!(EntityKind::pop_last(&mut f));
        assert!(!EntityKind::pop_last(&mut f));
    }
}
