//! Display text of Explorer conditions, shared by the query chips and the saved / recent lists.

use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::metatft_explorer_query::{ExplorerQuery, TraitCond, UnitCond};

/// "★★+ · 2+ đồ"; empty when any star and any number of items will do.
pub fn unit_detail(u: &UnitCond) -> String {
    let stars = "★".repeat(u.min_star as usize);
    let star = match (u.exact_star, u.min_star) {
        (true, _) => Some(format!("đúng {stars}")),
        (false, 0 | 1) => None,
        (false, _) => Some(format!("{stars}+")),
    };
    let items = u.items.map(item_count_label);
    [star, items].into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

/// `UnitCond::items` value: "không đồ", "1+ đồ", "2+ đồ", "3 đồ".
pub fn item_count_label(n: u8) -> String {
    match n {
        0 => "không đồ".into(),
        3.. => "3 đồ".into(),
        n => format!("{n}+ đồ"),
    }
}

/// Unit count of the trait's tier range: "4" (exact tier) or "4+".
pub fn trait_tier(snapshot: &MetaSnapshot, t: &TraitCond) -> String {
    let units = snapshot.traits.get(&t.id).and_then(|info| info.breakpoints.get((t.min_tier as usize).saturating_sub(1))).copied();
    match (units, t.min_tier == t.max_tier) {
        (Some(n), true) => format!("{n}"),
        (Some(n), false) => format!("{n}+"),
        (None, _) => format!("mốc {}", t.min_tier),
    }
}

/// One line for a whole filter set: "Jhin ★★+ + không có Thresh + Classical 4+ + Cấp 9".
pub fn query_summary(snapshot: &MetaSnapshot, q: &ExplorerQuery) -> String {
    let not = |excluded: bool| if excluded { "không có " } else { "" };
    let units = q.units.iter().map(|u| format!("{}{} {}", not(u.excluded), snapshot.unit_name(&u.id), unit_detail(u)).trim_end().to_string());
    let items = q.items.iter().map(|i| {
        let copies = if i.count > 1 { format!(" ×{}", i.count) } else { String::new() };
        let on = i.on_unit.as_ref().map(|u| format!(" trên {}", snapshot.unit_name(u))).unwrap_or_default();
        format!("{}{}{copies}{on}", not(i.excluded), snapshot.item_name(&i.item))
    });
    let traits = q.traits.iter().map(|t| format!("{}{} {}", not(t.excluded), snapshot.trait_name(&t.id), trait_tier(snapshot, t)));
    let level = q.level.map(|l| format!("Cấp {l}"));
    units.chain(items).chain(traits).chain(level).collect::<Vec<_>>().join(" + ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use tft_core::meta_snapshot::{ItemInfo, TraitInfo, UnitInfo};
    use tft_core::metatft_explorer_query::ItemCond;

    #[test]
    fn summary_names_every_condition() {
        let unit = |name: &str| UnitInfo { name: name.into(), ..Default::default() };
        let snapshot = MetaSnapshot {
            units: HashMap::from([("J".into(), unit("Jhin")), ("T".into(), unit("Thresh"))]),
            items: HashMap::from([("IE".into(), ItemInfo { name: "Vô Cực Kiếm".into(), ..Default::default() })]),
            traits: HashMap::from([("C".into(), TraitInfo { name: "Classical".into(), breakpoints: vec![2, 4], ..Default::default() })]),
            ..Default::default()
        };
        let mut q = ExplorerQuery { level: Some(9), ..Default::default() };
        q.put_unit(UnitCond { items: Some(2), ..UnitCond::new("J", 2) });
        q.put_unit(UnitCond { excluded: true, ..UnitCond::new("T", 1) });
        q.put_item(ItemCond { item: "IE".into(), on_unit: Some("J".into()), count: 2, excluded: false });
        q.set_trait("C", 2, 2);
        assert_eq!(query_summary(&snapshot, &q), "Jhin ★★+ · 2+ đồ + không có Thresh + Vô Cực Kiếm ×2 trên Jhin + Classical 4 + Cấp 9");
    }

    #[test]
    fn unit_details() {
        assert_eq!(unit_detail(&UnitCond::new("J", 1)), "");
        assert_eq!(unit_detail(&UnitCond { exact_star: true, items: Some(0), ..UnitCond::new("J", 1) }), "đúng ★ · không đồ");
        assert_eq!(unit_detail(&UnitCond { items: Some(3), ..UnitCond::new("J", 3) }), "★★★+ · 3 đồ");
    }
}
