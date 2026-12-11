//! Augment → related comps from the augment's own text (traits / champions it names), no stats.

use std::collections::HashMap;
use tft_core::augment_related_comps::augment_links;
use tft_core::meta_snapshot::{AugmentInfo, CompStats, MetaComp, MetaSnapshot, TraitInfo, UnitInfo};

#[test]
fn links_follow_the_traits_and_champions_named_in_the_description() {
    let comp = |id: &str, traits: &[(&str, u8)], units: &[&str], avg: f64| MetaComp {
        id: id.into(),
        traits: traits.iter().map(|(t, n)| (t.to_string(), *n)).collect(),
        units: units.iter().map(|u| u.to_string()).collect(),
        stats: CompStats { avg_place: avg, ..Default::default() },
        ..Default::default()
    };
    let aug = |name: &str, desc: &str| AugmentInfo { name: name.into(), desc: desc.into(), ..Default::default() };
    let s = MetaSnapshot {
        traits: HashMap::from([("hs".to_string(), TraitInfo { name: "Heartsteel".into(), ..Default::default() })]),
        units: HashMap::from([
            ("jhin".to_string(), UnitInfo { name: "Jhin".into(), cost: 4, traits: vec!["x".into()], ..Default::default() }),
            ("vi".to_string(), UnitInfo { name: "Vi".into(), cost: 1, traits: vec!["x".into()], ..Default::default() }),
        ]),
        augments: HashMap::from([
            ("crest".to_string(), aug("Ấn Heartsteel", "Nhận một Ấn Heartsteel.")),
            ("jhin_aug".to_string(), aug("Cò Súng", "Jhin bắn thêm. Vì vậy mạnh hơn.")),
            ("gold".to_string(), aug("Giàu Sụ", "Nhận 10 vàng.")),
        ]),
        comps: vec![comp("a", &[("hs", 1)], &["jhin"], 4.0), comp("b", &[("hs", 0)], &["vi"], 4.5), comp("c", &[], &[], 3.9)],
        ..Default::default()
    };
    let crest = augment_links(&s, "crest");
    assert_eq!(crest.traits, vec!["hs"]);
    assert_eq!(crest.comps, vec![0], "only comps where the trait is active");
    let jhin = augment_links(&s, "jhin_aug");
    assert_eq!(jhin.units, vec!["jhin"], "whole words only: 'Vì' / short names do not match Vi");
    assert_eq!(jhin.comps, vec![0]);
    assert_eq!(augment_links(&s, "gold"), Default::default(), "generic augment names nothing");
}
