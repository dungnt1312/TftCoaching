//! Recommended augments of a comp, from MetaTFT's web data (the pro guides' "Augments" tier list
//! in `comp_details.proComps`; the same lists feed MetaTFT's `comp_augment_tiers`). MetaTFT
//! publishes only a tier (S-D) per augment here - no placement / pick-rate numbers (its
//! `comp_details.augments` holds a single anonymous row). Never read from the live game (GEP).

/// Tier label of augments a guide builds the comp around ("featured"/core augments).
pub const FEATURED_TIER: &str = "★";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CompAugment {
    /// MetaTFT augment api name (`DA_FlowingTears`), a key of `MetaSnapshot::augments`.
    pub id: String,
    /// "★" (featured) or the tier label "S".."D".
    pub tier: String,
}

/// Sort rank of a tier label: featured first, then S..D, unknown labels last.
pub fn tier_rank(tier: &str) -> u8 {
    match tier {
        FEATURED_TIER => 0,
        "S" => 1,
        "A" => 2,
        "B" => 3,
        "C" => 4,
        "D" => 5,
        _ => 6,
    }
}

/// One entry per augment id keeping its best tier, ordered by tier (stable: first seen first).
pub fn dedupe_best_tier(list: Vec<CompAugment>) -> Vec<CompAugment> {
    let mut out: Vec<CompAugment> = Vec::new();
    for a in list {
        match out.iter_mut().find(|o| o.id == a.id) {
            Some(existing) if tier_rank(&a.tier) < tier_rank(&existing.tier) => existing.tier = a.tier,
            Some(_) => {}
            None => out.push(a),
        }
    }
    out.sort_by_key(|a| tier_rank(&a.tier));
    out
}

/// Comp-level recommendation: the guides' augments merged (best guide first), best tier kept.
pub fn merge_guide_augments<'a>(guides: impl IntoIterator<Item = &'a [CompAugment]>) -> Vec<CompAugment> {
    dedupe_best_tier(guides.into_iter().flatten().cloned().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(id: &str, tier: &str) -> CompAugment {
        CompAugment { id: id.into(), tier: tier.into() }
    }

    #[test]
    fn keeps_best_tier_and_orders_by_tier() {
        let out = dedupe_best_tier(vec![a("B1", "A"), a("C1", "S"), a("B1", "S"), a("D1", "★"), a("E1", "B")]);
        let ids: Vec<(&str, &str)> = out.iter().map(|x| (x.id.as_str(), x.tier.as_str())).collect();
        assert_eq!(ids, [("D1", "★"), ("B1", "S"), ("C1", "S"), ("E1", "B")]);
    }
}
