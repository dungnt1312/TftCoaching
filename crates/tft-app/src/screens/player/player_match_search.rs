//! Search box of the match list: a match is kept when every word of the query appears in the name
//! of one of its champions, items or traits (accent-insensitive: "vo cuc" finds "Vô Cực Kiếm").

use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::player_profile::PlayerMatch;
use tft_core::text_search::SearchKey;

/// `query` must already be normalized (`tft_core::text_search::normalize`); empty keeps everything.
pub(crate) fn match_has_text(snapshot: &MetaSnapshot, m: &PlayerMatch, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    let mut names: Vec<String> = Vec::with_capacity(m.units.len() * 4 + m.traits.len());
    for unit in &m.units {
        names.push(snapshot.unit_name(&unit.id));
        names.extend(unit.items.iter().map(|item| snapshot.item_name(item)));
    }
    names.extend(m.traits.iter().map(|(id, _)| snapshot.trait_name(id)));
    SearchKey::new(names.iter().map(String::as_str)).matches(query)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tft_core::meta_snapshot::{ItemInfo, TraitInfo, UnitInfo};
    use tft_core::player_profile::MatchUnit;
    use tft_core::text_search::normalize;

    fn fixture() -> (MetaSnapshot, PlayerMatch) {
        let mut s = MetaSnapshot::default();
        s.units.insert("DA_Akali".into(), UnitInfo { name: "Akali".into(), ..Default::default() });
        s.items.insert("DA_IE".into(), ItemInfo { name: "Vô Cực Kiếm".into(), ..Default::default() });
        s.traits.insert("T_KDA".into(), TraitInfo { name: "K/DA".into(), ..Default::default() });
        let m = PlayerMatch {
            units: vec![MatchUnit { id: "DA_Akali".into(), stars: 2, items: vec!["DA_IE".into()] }],
            traits: vec![("T_KDA".into(), 2)],
            ..Default::default()
        };
        (s, m)
    }

    #[test]
    fn finds_by_unit_item_or_trait_without_accents() {
        let (s, m) = fixture();
        for q in ["akali", "vo cuc", "k da", "AKALI vo cuc kiem"] {
            assert!(match_has_text(&s, &m, &normalize(q)), "{q}");
        }
        assert!(!match_has_text(&s, &m, &normalize("thresh")));
        assert!(match_has_text(&s, &m, ""));
    }
}
