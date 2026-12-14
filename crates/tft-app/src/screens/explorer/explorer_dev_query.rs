//! Dev aid for off-screen screenshots: `TFT_EXPLORER_QUERY` presets the query, comma separated
//! `unit:<id>[:<minStar>[:<minItems>]]`, `item:<id>[@<unitId>]`, `trait:<id>[:<minTier>]`,
//! `level:<n>`; a leading `!` (`!unit:…`, not for level) excludes it.
//! `TFT_EXPLORER_PICKER=search|bookmarks` opens the filter search list / saved filters,
//! `TFT_EXPLORER_TAB=units|items|builds|traits|comps|extra-traits|games|server|rank|level` a result tab.

use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::metatft_explorer_query::{ExplorerQuery, ItemCond, TraitCond, UnitCond};

pub fn query_from_env(snapshot: &MetaSnapshot) -> ExplorerQuery {
    let mut query = ExplorerQuery::default();
    let Ok(spec) = std::env::var("TFT_EXPLORER_QUERY") else { return query };
    for part in spec.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (excluded, part) = part.strip_prefix('!').map_or((false, part), |rest| (true, rest));
        let mut fields = part.split(':');
        let (kind, id) = (fields.next().unwrap_or(""), fields.next().unwrap_or(""));
        let mut number = || fields.next().and_then(|n| n.parse::<u8>().ok());
        match kind {
            "unit" => {
                let min_star = number().unwrap_or(1);
                query.put_unit(UnitCond { items: number(), excluded, ..UnitCond::new(id, min_star) });
            }
            "item" => {
                let (item, on_unit) = id.split_once('@').map_or((id, None), |(item, unit)| (item, Some(unit.to_string())));
                query.put_item(ItemCond { item: item.to_string(), on_unit, count: 1, excluded });
            }
            "trait" => {
                let tiers = snapshot.traits.get(id).map(|t| t.breakpoints.len() as u8).unwrap_or(1).max(1);
                query.put_trait(TraitCond { id: id.to_string(), min_tier: number().unwrap_or(1), max_tier: tiers, excluded });
            }
            "level" => query.level = id.parse().ok(),
            other => eprintln!("TFT_EXPLORER_QUERY: unknown condition '{other}'"),
        }
    }
    query
}
