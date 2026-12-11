//! "Lõi này hợp đội hình nào" without augment statistics (Riot forbids augment win rates /
//! placements): the traits and champions an augment's own description names, and the meta comps
//! that play those traits (active) or champions. Generic augments (economy, items…) name none.

use crate::meta_snapshot::MetaSnapshot;
use crate::text_search::normalize;

/// Shortest name worth matching in a description (avoids "Vi" matching inside words).
const MIN_NAME_CHARS: usize = 3;
pub const MAX_RELATED_COMPS: usize = 4;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AugmentLinks {
    /// Trait ids named in the description.
    pub traits: Vec<String>,
    /// Champion ids named in the description.
    pub units: Vec<String>,
    /// Indexes into `MetaSnapshot::comps`, best first, playing one of those traits / champions.
    pub comps: Vec<usize>,
}

/// Whole-word, accent-insensitive "does `text` mention `name`".
fn mentions(text: &str, name: &str) -> bool {
    let name = normalize(name);
    if name.chars().count() < MIN_NAME_CHARS {
        return false;
    }
    let padded = format!(" {text} ");
    padded.contains(&format!(" {name} "))
}

pub fn augment_links(s: &MetaSnapshot, augment: &str) -> AugmentLinks {
    let Some(info) = s.augments.get(augment) else { return AugmentLinks::default() };
    let text = normalize(&format!("{} {}", info.name, info.desc));
    let mut traits: Vec<String> = s.traits.iter().filter(|(_, t)| mentions(&text, &t.name)).map(|(id, _)| id.clone()).collect();
    traits.sort();
    let mut units: Vec<String> = s.champion_pool().into_iter().filter(|(_, u)| mentions(&text, &u.name)).map(|(id, _)| id.to_string()).collect();
    units.sort();
    let comps = s
        .comps
        .iter()
        .enumerate()
        .filter(|(_, c)| !c.situational)
        .filter(|(_, c)| c.traits.iter().any(|(t, tier)| *tier > 0 && traits.contains(t)) || c.units.iter().any(|u| units.contains(u)))
        .map(|(i, _)| i)
        .take(MAX_RELATED_COMPS)
        .collect();
    AugmentLinks { traits, units, comps }
}
