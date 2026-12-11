//! Query model of the "Khám phá" (Explorer) page and its translation to MetaTFT's
//! `tft-explorer-api` filter parameters. Every condition is AND-ed; a unit's star level is a
//! comma list (OR) of exact tiers, so "2★ or better" = tiers 2,3,4.
//!
//! Verified against api-hc.metatft.com (see docs/system-architecture.md):
//! - unit, any star      `unit_unique=<unit>-1`
//! - unit, min star `s`  `unit_tier_numitems_unique=<unit>-1_<s>_.*,<unit>-1_<s+1>_.*,…`
//! - item                `item_unique=<item>-<n>`; on a unit `unit_item_unique=<unit>-1%26<item>-<n>`
//!                       (n = at least that many copies; the same param twice does NOT mean 2 copies)
//! - trait tiers         `trait=<trait>_<t>,<trait>_<t+1>,…` (t = 1-based breakpoint index)
//! - player level        `level=<n>`

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitCond {
    pub id: String,
    /// 1 = any star, 2 / 3 = at least that many stars.
    pub min_star: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemCond {
    pub item: String,
    /// Unit that must hold the item (None = anywhere on the board).
    pub on_unit: Option<String>,
    /// At least this many copies (1-3).
    pub count: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraitCond {
    pub id: String,
    /// 1-based breakpoint indices, `min_tier..=max_tier`.
    pub min_tier: u8,
    pub max_tier: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExplorerQuery {
    pub units: Vec<UnitCond>,
    pub items: Vec<ItemCond>,
    pub traits: Vec<TraitCond>,
    pub level: Option<u8>,
}

/// Highest star level the API knows (units can reach 4★ in some sets).
const MAX_STAR: u8 = 4;

impl ExplorerQuery {
    pub fn is_empty(&self) -> bool {
        self.units.is_empty() && self.items.is_empty() && self.traits.is_empty() && self.level.is_none()
    }

    /// Adds or replaces the unit condition (a unit appears once).
    pub fn set_unit(&mut self, id: &str, min_star: u8) {
        let min_star = min_star.clamp(1, 3);
        match self.units.iter_mut().find(|u| u.id == id) {
            Some(u) => u.min_star = min_star,
            None => self.units.push(UnitCond { id: id.to_string(), min_star }),
        }
    }

    /// Adds an item condition (1 copy) unless the same (item, unit) pair is already there.
    pub fn add_item(&mut self, item: &str, on_unit: Option<&str>) {
        if !self.items.iter().any(|c| c.item == item && c.on_unit.as_deref() == on_unit) {
            self.set_item_copies(item, on_unit, 1);
        }
    }

    /// Adds or replaces the (item, unit) condition with "at least `count` copies".
    pub fn set_item_copies(&mut self, item: &str, on_unit: Option<&str>, count: u8) {
        let count = count.clamp(1, 3);
        match self.items.iter_mut().find(|c| c.item == item && c.on_unit.as_deref() == on_unit) {
            Some(c) => c.count = count,
            None => self.items.push(ItemCond { item: item.to_string(), on_unit: on_unit.map(str::to_string), count }),
        }
    }

    /// Pins a whole item set on `unit`: duplicates become a copy count (2 Deathblades = `-2`).
    pub fn add_item_set(&mut self, unit: &str, items: &[String]) {
        for item in items {
            let copies = items.iter().filter(|i| *i == item).count() as u8;
            self.set_item_copies(item, Some(unit), copies);
        }
    }

    /// Adds or replaces the trait condition (a trait appears once).
    pub fn set_trait(&mut self, id: &str, min_tier: u8, max_tier: u8) {
        let min_tier = min_tier.max(1);
        let max_tier = max_tier.max(min_tier);
        match self.traits.iter_mut().find(|t| t.id == id) {
            Some(t) => (t.min_tier, t.max_tier) = (min_tier, max_tier),
            None => self.traits.push(TraitCond { id: id.to_string(), min_tier, max_tier }),
        }
    }

    pub fn has_unit(&self, id: &str) -> bool {
        self.units.iter().any(|u| u.id == id)
    }

    pub fn has_item(&self, item: &str) -> bool {
        self.items.iter().any(|i| i.item == item)
    }

    pub fn has_trait(&self, id: &str) -> bool {
        self.traits.iter().any(|t| t.id == id)
    }

    /// `&key=value` pairs to append to the base filter query. Deterministic order (cache key).
    pub fn params(&self) -> String {
        let mut out = String::new();
        for u in &self.units {
            if u.min_star <= 1 {
                out.push_str(&format!("&unit_unique={}-1", u.id));
            } else {
                let tiers: Vec<String> = (u.min_star..=MAX_STAR).map(|s| format!("{}-1_{s}_.*", u.id)).collect();
                out.push_str(&format!("&unit_tier_numitems_unique={}", tiers.join(",")));
            }
        }
        for i in &self.items {
            match &i.on_unit {
                Some(unit) => out.push_str(&format!("&unit_item_unique={unit}-1%26{}-{}", i.item, i.count.max(1))),
                None => out.push_str(&format!("&item_unique={}-{}", i.item, i.count.max(1))),
            }
        }
        for t in &self.traits {
            let tiers: Vec<String> = (t.min_tier..=t.max_tier).map(|n| format!("{}_{n}", t.id)).collect();
            out.push_str(&format!("&trait={}", tiers.join(",")));
        }
        if let Some(level) = self.level {
            out.push_str(&format!("&level={level}"));
        }
        out
    }
}
