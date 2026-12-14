//! The choices of the "Bộ lọc" panel: every champion / trait / item / component / augment some meta
//! comp uses, grouped the way players look for them (by cost, item kind, augment rarity), each with
//! the number of comps it would leave next to the criteria already chosen. Pure.

use crate::comp_search_suggest::{EntityEntry, EntityIndex, EntityKind, Section};
use crate::meta_snapshot::{ItemKind, MetaSnapshot};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub struct Facet {
    pub kind: EntityKind,
    pub id: String,
    pub name: String,
    /// Comps of the allowed ones that use it; 0 = picking it would empty the list.
    pub comps: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FacetGroup {
    pub section: Section,
    pub label: String,
    pub facets: Vec<Facet>,
}

/// (sort position, label) of an entry's group within its section.
fn group_of(snapshot: &MetaSnapshot, e: &EntityEntry) -> (u8, String) {
    match e.kind {
        EntityKind::Unit => {
            let cost = snapshot.unit_cost(&e.id);
            (cost, format!("{cost} vàng"))
        }
        EntityKind::Trait => (0, "Tộc/Hệ".into()),
        EntityKind::Component => (0, "Mảnh đồ".into()),
        EntityKind::Item => {
            let (pos, label) = match snapshot.items.get(&e.id).map(|i| i.kind) {
                Some(ItemKind::Completed) => (1, "Thành phẩm"),
                Some(ItemKind::Emblem) => (2, "Ấn"),
                Some(ItemKind::Artifact) => (3, "Tạo Tác"),
                Some(ItemKind::Radiant) => (4, "Ánh Sáng"),
                _ => (5, "Khác"),
            };
            (pos, label.into())
        }
        EntityKind::Augment => {
            let (pos, label) = match snapshot.augments.get(&e.id).map(|a| a.rarity.as_str()) {
                Some("Silver") => (0, "Bạc"),
                Some("Gold") => (1, "Vàng"),
                Some("Prismatic") => (2, "Kim Cương"),
                _ => (3, "Khác"),
            };
            (pos, label.into())
        }
    }
}

/// Groups of `section`, names sorted inside each (a fixed order: tiles never jump while filtering).
/// `allowed[i]` = comp `i` passes the current filter; `query` is normalized, empty = everything.
pub fn facet_groups(snapshot: &MetaSnapshot, index: &EntityIndex, section: Section, allowed: &[bool], query: &str) -> Vec<FacetGroup> {
    let mut groups: BTreeMap<(u8, String), Vec<(&str, Facet)>> = BTreeMap::new();
    for e in index.iter().filter(|e| e.kind.section() == section && e.key.contains(query)) {
        let comps = e.comps.iter().filter(|&&i| allowed.get(i).copied().unwrap_or(false)).count();
        groups.entry(group_of(snapshot, e)).or_default().push((&e.key, Facet { kind: e.kind, id: e.id.clone(), name: e.name.clone(), comps }));
    }
    groups
        .into_iter()
        .map(|((_, label), mut facets)| {
            facets.sort_by(|a, b| a.0.cmp(b.0).then_with(|| a.1.id.cmp(&b.1.id)));
            FacetGroup { section, label, facets: facets.into_iter().map(|(_, f)| f).collect() }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::comp_filter_facts::CompFacts;
    use crate::comp_search_suggest::build_entity_index;
    use crate::meta_snapshot::{ItemInfo, MetaComp, UnitInfo};

    #[test]
    fn groups_by_cost_and_kind_and_counts_allowed_comps() {
        let mut s = MetaSnapshot::default();
        for (id, name, cost) in [("z", "Zed", 1), ("a", "Ánh", 1), ("k", "Kai", 5)] {
            s.units.insert(id.into(), UnitInfo { name: name.into(), cost, ..Default::default() });
        }
        for (id, kind) in [("rad", ItemKind::Radiant), ("ie", ItemKind::Completed)] {
            s.items.insert(id.into(), ItemInfo { name: id.into(), kind, ..Default::default() });
        }
        let comp = |id: &str, units: &[&str]| MetaComp { id: id.into(), units: units.iter().map(|u| u.to_string()).collect(), ..Default::default() };
        s.comps = vec![comp("1", &["z", "a"]), comp("2", &["z", "k"])];
        let facts = CompFacts { items: ["rad".to_string(), "ie".to_string()].into(), ..Default::default() };
        let index = build_entity_index(&s, |c| (c.id == "1").then_some(&facts));

        let units = facet_groups(&s, &index, Section::Unit, &[false, true], "");
        let shape: Vec<(&str, Vec<(&str, usize)>)> = units.iter().map(|g| (g.label.as_str(), g.facets.iter().map(|f| (f.name.as_str(), f.comps)).collect())).collect();
        assert_eq!(shape, [("1 vàng", vec![("Ánh", 0), ("Zed", 1)]), ("5 vàng", vec![("Kai", 1)])]);

        let items = facet_groups(&s, &index, Section::Item, &[true, true], "");
        assert_eq!(items.iter().map(|g| g.label.as_str()).collect::<Vec<_>>(), ["Thành phẩm", "Ánh Sáng"]);

        let found = facet_groups(&s, &index, Section::Unit, &[true, true], "anh");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].facets.len(), 1);
    }
}
