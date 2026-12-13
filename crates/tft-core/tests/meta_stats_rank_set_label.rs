//! The rank filter label: "Mọi rank" only for the full set, other sets get their own wording.

use tft_core::meta_stats_rank_set::{Rank, RankSet};

#[test]
fn every_rank_label_is_only_for_the_full_set() {
    assert_eq!(RankSet::all().label(), "Mọi rank");
}

#[test]
fn iron_and_above_without_unknown_is_not_every_rank() {
    let iron_plus = RankSet::from_floor(Rank::Iron);
    assert_ne!(iron_plus, RankSet::all());
    assert_eq!(iron_plus.label(), "Sắt+");
    // Different filters sent to MetaTFT never share a label.
    assert_ne!(iron_plus.param(), RankSet::all().param());
}

#[test]
fn other_labels_are_unchanged() {
    assert_eq!(RankSet::default().label(), "Bạch Kim+");
    assert_eq!(RankSet::only(Rank::Diamond).label(), "Kim Cương");
    assert_eq!(RankSet::only(Rank::Challenger).label(), Rank::Challenger.label());
    let three = RankSet::only(Rank::Gold).toggled(Rank::Diamond).toggled(Rank::Master);
    assert_eq!(three.label(), "3 rank");
}
