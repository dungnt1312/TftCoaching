//! Dev aid for off-screen screenshots: `TFT_EXPLORER_QUERY` presets the query, comma separated
//! `unit:<id>[:<minStar>]`, `item:<id>[@<unitId>]`, `trait:<id>[:<minTier>]`, `level:<n>`;
//! `TFT_EXPLORER_PICKER=unit|item|trait|level` opens that picker.

use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::metatft_explorer_query::ExplorerQuery;

pub fn query_from_env(snapshot: &MetaSnapshot) -> ExplorerQuery {
    let mut query = ExplorerQuery::default();
    let Ok(spec) = std::env::var("TFT_EXPLORER_QUERY") else { return query };
    for part in spec.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let mut fields = part.split(':');
        let (kind, id) = (fields.next().unwrap_or(""), fields.next().unwrap_or(""));
        let n: Option<u8> = fields.next().and_then(|n| n.parse().ok());
        match kind {
            "unit" => query.set_unit(id, n.unwrap_or(1)),
            "item" => match id.split_once('@') {
                Some((item, unit)) => query.add_item(item, Some(unit)),
                None => query.add_item(id, None),
            },
            "trait" => {
                let tiers = snapshot.traits.get(id).map(|t| t.breakpoints.len() as u8).unwrap_or(1).max(1);
                query.set_trait(id, n.unwrap_or(1), tiers);
            }
            "level" => query.level = id.parse().ok(),
            other => eprintln!("TFT_EXPLORER_QUERY: unknown condition '{other}'"),
        }
    }
    query
}
