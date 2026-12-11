//! Hand-built snapshot: components SW, BOW, ROD; completed X = SW+BOW, Y = ROD+ROD.

use tft_core::meta_snapshot::{CarryBuild, CompStats, ItemInfo, ItemKind, MetaComp, MetaSnapshot};
use tft_core::starting_components_finder::{CraftPair, craftable_from, find_comps};

fn item(name: &str, kind: ItemKind, recipe: &[&str]) -> ItemInfo {
    ItemInfo { name: name.into(), recipe: recipe.iter().map(|s| s.to_string()).collect(), kind, ..Default::default() }
}

fn comp(id: &str, avg: f64, carry: &str, items: &[&str]) -> MetaComp {
    MetaComp {
        id: id.into(),
        carries: vec![CarryBuild { unit: carry.into(), items: items.iter().map(|s| s.to_string()).collect(), avg_place: avg }],
        stats: CompStats { avg_place: avg, ..Default::default() },
        ..Default::default()
    }
}

fn snapshot(comps: Vec<MetaComp>) -> MetaSnapshot {
    let mut s = MetaSnapshot::default();
    for (id, name) in [("SW", "Kiếm"), ("BOW", "Cung"), ("ROD", "Gậy")] {
        s.items.insert(id.into(), item(name, ItemKind::Component, &[]));
    }
    s.items.insert("X".into(), item("Xa", ItemKind::Completed, &["SW", "BOW"]));
    s.items.insert("Y".into(), item("Yo", ItemKind::Completed, &["ROD", "ROD"]));
    s.comps = comps;
    s
}

fn held(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|s| s.to_string()).collect()
}

#[test]
fn empty_held_gives_nothing() {
    let s = snapshot(vec![comp("a", 4., "U", &["X"])]);
    assert!(find_comps(&s, &[]).is_empty());
    assert!(craftable_from(&s, &[]).is_empty());
}

#[test]
fn fit_counts_duplicates_only_up_to_what_the_comp_needs() {
    // Comp wants one SW (via X = SW+BOW) and one BOW; holding SW twice uses only one copy.
    let s = snapshot(vec![comp("a", 4., "U", &["X"])]);
    let r = find_comps(&s, &held(&["SW", "SW", "ROD"]));
    assert_eq!(r[0].used, vec![("SW".to_string(), 1)]);
    assert_eq!(r[0].used_total, 1);
    assert!((r[0].fit - 1. / 3.).abs() < 1e-9);
    // Comp needing two ROD (Y) uses both held copies.
    let s = snapshot(vec![comp("b", 4., "U", &["Y"])]);
    let r = find_comps(&s, &held(&["ROD", "ROD"]));
    assert_eq!(r[0].used_total, 2);
    assert!((r[0].fit - 1.).abs() < 1e-9);
}

#[test]
fn pair_bonus_only_when_a_carry_builds_the_crafted_item() {
    // "other" wants two BOW (item Z): it uses the held BOW but cannot craft anything from SW+BOW.
    let mut s = snapshot(vec![comp("builds", 4., "Jhin", &["X"]), comp("other", 4., "Zed", &["Z"])]);
    s.items.insert("Z".into(), item("Zo", ItemKind::Completed, &["BOW", "BOW"]));
    let r = find_comps(&s, &held(&["SW", "BOW"]));
    let builds = r.iter().find(|m| m.comp_index == 0).unwrap();
    let other = r.iter().find(|m| m.comp_index == 1).unwrap();
    assert_eq!(builds.pairs, vec![CraftPair { item: "X".into(), unit: "Jhin".into() }]);
    assert!(other.pairs.is_empty());
    assert!(builds.score > other.score);
    assert_eq!(r[0].comp_index, 0);
}

#[test]
fn same_component_pair_needs_two_copies() {
    let s = snapshot(vec![comp("a", 4., "U", &["Y"])]);
    assert!(find_comps(&s, &held(&["ROD"]))[0].pairs.is_empty());
    assert_eq!(find_comps(&s, &held(&["ROD", "ROD"]))[0].pairs.len(), 1);
}

#[test]
fn strength_is_normalized_across_comps() {
    let s = snapshot(vec![comp("best", 3., "U", &["X"]), comp("mid", 4., "U", &["X"]), comp("worst", 5., "U", &["X"])]);
    let r = find_comps(&s, &held(&["SW"]));
    let strength = |i: usize| r.iter().find(|m| m.comp_index == i).unwrap().strength;
    assert!((strength(0) - 1.).abs() < 1e-9);
    assert!((strength(1) - 0.5).abs() < 1e-9);
    assert!(strength(2).abs() < 1e-9);
    assert_eq!(r[0].comp_index, 0);
}

#[test]
fn situational_comps_are_penalized_not_excluded() {
    let mut sit = comp("sit", 4., "U", &["X"]);
    sit.situational = true;
    let s = snapshot(vec![comp("norm", 4., "U", &["X"]), sit]);
    let r = find_comps(&s, &held(&["SW"]));
    assert_eq!(r.len(), 2);
    assert_eq!(r[0].comp_index, 0);
    assert!(r[0].score > r[1].score);
}

#[test]
fn strength_ignores_situational_outliers_and_stays_in_range() {
    let mut sit = comp("sit", 6., "U", &["X"]);
    sit.situational = true;
    let mut sit_good = comp("sit_good", 2., "U", &["X"]);
    sit_good.situational = true;
    let s = snapshot(vec![comp("best", 4., "U", &["X"]), comp("worst", 5., "U", &["X"]), sit, sit_good]);
    let r = find_comps(&s, &held(&["SW"]));
    let strength = |i: usize| r.iter().find(|m| m.comp_index == i).unwrap().strength;
    // Range comes from the two mainstream comps only; situational ones clamp to 0..1.
    assert!((strength(0) - 1.).abs() < 1e-9);
    assert!(strength(1).abs() < 1e-9);
    assert!(strength(2).abs() < 1e-9);
    assert!((strength(3) - 1.).abs() < 1e-9);
}

#[test]
fn comps_using_none_of_the_held_components_are_excluded() {
    // "far" is the strongest comp but needs ROD x2 only; held SW,BOW fits only "near".
    let s = snapshot(vec![comp("near", 5., "U", &["X"]), comp("far", 3., "U", &["Y"])]);
    let r = find_comps(&s, &held(&["SW", "BOW"]));
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].comp_index, 0);
    assert!(r[0].used_total > 0);
    // A situational comp with zero fit is excluded as well.
    let mut sit = comp("sit", 3., "U", &["Y"]);
    sit.situational = true;
    let s = snapshot(vec![comp("near", 5., "U", &["X"]), sit]);
    assert_eq!(find_comps(&s, &held(&["SW", "BOW"])).len(), 1);
}

#[test]
fn pair_bonus_counts_each_crafted_item_once() {
    // Two carries building the same X give two listed pairs but one bonus.
    let one = comp("one", 4., "A", &["X"]);
    let mut two = comp("two", 4., "A", &["X"]);
    two.carries.push(CarryBuild { unit: "B".into(), items: vec!["X".into()], avg_place: 4. });
    let s = snapshot(vec![one, two]);
    let r = find_comps(&s, &held(&["SW", "BOW", "ROD"]));
    let get = |i: usize| r.iter().find(|m| m.comp_index == i).unwrap();
    assert_eq!(get(1).pairs.len(), 2);
    assert!((get(0).score - get(1).score).abs() < 1e-9);
}

#[test]
fn craftable_list_is_deduped_and_sorted() {
    let s = snapshot(vec![]);
    // SW+BOW -> X (found from either order, only once); ROD x2 -> Y; single ROD alone -> nothing.
    assert_eq!(craftable_from(&s, &held(&["BOW", "SW", "SW", "ROD"])), vec!["X".to_string()]);
    assert_eq!(craftable_from(&s, &held(&["ROD", "ROD", "SW", "BOW"])), vec!["X".to_string(), "Y".to_string()]);
    assert!(craftable_from(&s, &held(&["ROD", "SW"])).is_empty());
}
