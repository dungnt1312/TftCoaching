//! What one comp can be filtered by beyond its snapshot row: every item worth holding for it and
//! every augment that fits it. Built once per comp when the snapshot / its detail arrives; the quick
//! filter, its facets and the search suggestions all read these, so they always agree. Pure.

use crate::comp_details::CompDetails;
use crate::meta_snapshot::{ItemKind, MetaComp, MetaSnapshot};
use crate::text_search::normalize;
use std::collections::{BTreeSet, HashMap, HashSet};

/// Shortest trait / champion name looked up in augment texts ("Vi" would match inside sentences).
const MIN_NAME_CHARS: usize = 3;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CompFacts {
    pub items: BTreeSet<String>,
    pub augments: BTreeSet<String>,
}

/// Augments whose own text names a trait or champion, with the ids they name. MetaTFT only tags
/// augments on comps that have a pro guide; these links cover the trait / champion augments of the
/// others. Champion links are kept only for augments that name no trait. No augment statistics are involved.
#[derive(Debug, Clone, Default)]
pub struct AugmentMentions {
    by_trait: HashMap<String, Vec<String>>,
    by_unit: HashMap<String, Vec<String>>,
}

pub fn augment_mentions(snapshot: &MetaSnapshot) -> AugmentMentions {
    let texts: Vec<(&String, String)> = snapshot.augments.iter().map(|(id, a)| (id, format!(" {} ", normalize(&format!("{} {}", a.name, a.desc))))).collect();
    let naming = |name: &str| -> Vec<String> {
        let name = normalize(name);
        if name.chars().count() < MIN_NAME_CHARS {
            return Vec::new();
        }
        let word = format!(" {name} ");
        texts.iter().filter(|(_, text)| text.contains(&word)).map(|(id, _)| (*id).clone()).collect()
    };
    let by_trait: HashMap<String, Vec<String>> = snapshot.traits.iter().map(|(id, t)| (id.clone(), naming(&t.name))).collect();
    // A trait augment usually also hands out a champion ("Nhận 1 Elise"): it belongs to the trait's
    // comps, not to every comp playing that champion.
    let of_traits: HashSet<&String> = by_trait.values().flatten().collect();
    let by_unit = snapshot
        .units
        .iter()
        .filter(|(_, u)| !u.traits.is_empty())
        .map(|(id, u)| (id.clone(), naming(&u.name).into_iter().filter(|a| !of_traits.contains(a)).collect()))
        .collect();
    AugmentMentions { by_trait, by_unit }
}

/// Facts of `comp`; without `details` (not loaded yet) only the carries' main builds and the
/// augments naming its traits / champions are known.
///
/// Standard items count when a carry builds them: across all units nearly every comp uses nearly
/// every standard item, which would filter nothing. Artifacts, radiants, emblems and special items
/// are rare drops, so any unit of the comp holding one counts.
pub fn comp_facts(snapshot: &MetaSnapshot, mentions: &AugmentMentions, comp: &MetaComp, details: Option<&CompDetails>) -> CompFacts {
    let mut facts = CompFacts { items: comp.carries.iter().flat_map(|c| c.items.iter().cloned()).collect(), augments: BTreeSet::new() };
    let named = comp.traits.iter().filter(|(_, tier)| *tier > 0).filter_map(|(t, _)| mentions.by_trait.get(t));
    facts.augments.extend(named.chain(comp.units.iter().filter_map(|u| mentions.by_unit.get(u))).flatten().cloned());
    if let Some(d) = details {
        let carry_builds = comp.carries.iter().filter_map(|c| d.builds.get(&c.unit)).flatten();
        facts.items.extend(carry_builds.flat_map(|b| b.items.iter().cloned()));
        let rare = |id: &&String| snapshot.items.get(*id).is_some_and(|i| matches!(i.kind, ItemKind::Artifact | ItemKind::Radiant | ItemKind::Emblem | ItemKind::Other));
        facts.items.extend(d.build_items.iter().filter(rare).cloned());
        facts.augments.extend(d.augments.iter().map(|a| a.id.clone()));
    }
    // Loose components on a unit are unfinished items; the "Mảnh đồ" criterion covers components.
    facts.items.retain(|id| snapshot.items.get(id).map(|i| i.kind) != Some(ItemKind::Component));
    facts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::comp_augments::CompAugment;
    use crate::comp_details::UnitBuild;
    use crate::meta_snapshot::{AugmentInfo, CarryBuild, ItemInfo, TraitInfo, UnitInfo};

    fn set(ids: &[&str]) -> BTreeSet<String> {
        ids.iter().map(|s| s.to_string()).collect()
    }

    fn snapshot() -> MetaSnapshot {
        let mut s = MetaSnapshot::default();
        for (id, kind) in [("ie", ItemKind::Completed), ("gs", ItemKind::Completed), ("warmog", ItemKind::Completed), ("art", ItemKind::Artifact), ("bow", ItemKind::Component)] {
            s.items.insert(id.into(), ItemInfo { name: id.into(), kind, ..Default::default() });
        }
        s.traits.insert("rock".into(), TraitInfo { name: "Rock".into(), ..Default::default() });
        s.traits.insert("jazz".into(), TraitInfo { name: "Jazz".into(), ..Default::default() });
        s.units.insert("vi".into(), UnitInfo { name: "Vi".into(), traits: vec!["rock".into()], ..Default::default() });
        for (id, desc) in [("a_rock", "Nhận 1 Ấn Rock."), ("a_jazz", "Đội Jazz mạnh hơn"), ("a_rocket", "Rocket vi phạm"), ("a_guide", "Nhận vàng")] {
            s.augments.insert(id.into(), AugmentInfo { name: id.into(), desc: desc.into(), ..Default::default() });
        }
        s
    }

    fn comp() -> MetaComp {
        MetaComp { units: vec!["vi".into(), "tank".into()], traits: vec![("rock".into(), 1), ("jazz".into(), 0)], carries: vec![CarryBuild { unit: "vi".into(), items: vec!["ie".into()], avg_place: 4. }], ..Default::default() }
    }

    #[test]
    fn without_details_only_main_builds_and_named_augments() {
        let s = snapshot();
        let f = comp_facts(&s, &augment_mentions(&s), &comp(), None);
        assert_eq!(f.items, set(&["ie"]));
        // Inactive Jazz, "Rocket" and the 2-letter name "Vi" do not link.
        assert_eq!(f.augments, set(&["a_rock"]));
    }

    #[test]
    fn a_trait_augment_giving_a_champion_stays_with_the_trait() {
        let mut s = snapshot();
        s.units.insert("elise".into(), UnitInfo { name: "Elise".into(), traits: vec!["rock".into()], ..Default::default() });
        for (id, desc) in [("a_jazz_gift", "Đội Jazz mạnh hơn. Nhận 1 Elise."), ("a_elise", "Nhận 1 Elise. Elise mạnh nhất trở thành Sát Thủ.")] {
            s.augments.insert(id.into(), AugmentInfo { name: id.into(), desc: desc.into(), ..Default::default() });
        }
        let comp = MetaComp { units: vec!["elise".into()], ..Default::default() };
        assert_eq!(comp_facts(&s, &augment_mentions(&s), &comp, None).augments, set(&["a_elise"]));
    }

    #[test]
    fn details_add_carry_builds_rare_items_and_guide_augments() {
        let s = snapshot();
        let build = |items: &[&str]| UnitBuild { items: items.iter().map(|i| i.to_string()).collect(), ..Default::default() };
        let mut d = CompDetails { build_items: vec!["art".into(), "bow".into(), "gs".into(), "warmog".into()], ..Default::default() };
        d.builds.insert("vi".into(), vec![build(&["gs", "bow"])]);
        d.builds.insert("tank".into(), vec![build(&["warmog", "art"])]);
        d.augments.push(CompAugment { id: "a_guide".into(), tier: "S".into() });
        let f = comp_facts(&s, &augment_mentions(&s), &comp(), Some(&d));
        assert_eq!(f.items, set(&["art", "gs", "ie"]), "a tank's standard item and loose components do not count");
        assert_eq!(f.augments, set(&["a_guide", "a_rock"]));
    }
}
