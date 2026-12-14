//! Query model of the "Khám phá" (Explorer) page and its translation to MetaTFT's
//! `tft-explorer-api` filter parameters. Every condition is AND-ed; a unit's star level is a
//! comma list (OR) of exact tiers, so "2★ or better" = tiers 2,3,4.
//!
//! Verified against api-hc.metatft.com (see docs/system-architecture.md):
//! - unit, any star / items  `unit_unique=<unit>-1`
//! - unit, star + item count `unit_tier_numitems_unique=<unit>-1_<star>_<items>,…` (`.*` = any)
//! - item                `item_unique=<item>-<n>`; on a unit `unit_item_unique=<unit>-1%26<item>-<n>`
//!                       (n = at least that many copies; the same param twice does NOT mean 2 copies)
//! - trait tiers         `trait=<trait>_<t>,<trait>_<t+1>,…` (t = 1-based breakpoint index)
//! - player level        `level=<n>`
//! - exclusion           ONE `!` before the value negates the whole comma list (`trait=!X_1,X_2`);
//!                       a `!` before every list entry means something else.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitCond {
    pub id: String,
    /// 1 = any star, 2 / 3 = at least that many stars (exactly that many with `exact_star`).
    pub min_star: u8,
    #[serde(default)]
    pub exact_star: bool,
    /// Items held: `None` = any number, `Some(0)` = none, `Some(n)` = at least n (1-3).
    #[serde(default)]
    pub items: Option<u8>,
    /// Boards WITHOUT a unit matching the above.
    #[serde(default)]
    pub excluded: bool,
}

impl UnitCond {
    /// "At least `min_star` stars", any number of items.
    pub fn new(id: &str, min_star: u8) -> Self {
        Self { id: id.to_string(), min_star, exact_star: false, items: None, excluded: false }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemCond {
    pub item: String,
    /// Unit that must hold the item (None = anywhere on the board).
    pub on_unit: Option<String>,
    /// At least this many copies (1-3).
    pub count: u8,
    /// Boards without that item (on that unit).
    #[serde(default)]
    pub excluded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraitCond {
    pub id: String,
    /// 1-based breakpoint indices, `min_tier..=max_tier`.
    pub min_tier: u8,
    pub max_tier: u8,
    /// Boards where none of those tiers is active.
    #[serde(default)]
    pub excluded: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExplorerQuery {
    pub units: Vec<UnitCond>,
    pub items: Vec<ItemCond>,
    pub traits: Vec<TraitCond>,
    pub level: Option<u8>,
}

/// Highest star level the API knows (units can reach 4★ in some sets).
const MAX_STAR: u8 = 4;
/// Item slots of a unit.
const MAX_ITEMS: u8 = 3;
/// Trait breakpoints never go past this (bounds a hand-edited bookmark file).
const MAX_TIER: u8 = 12;

/// Adds `cond`, or replaces the one `same` finds.
fn put<T>(list: &mut Vec<T>, cond: T, same: impl Fn(&T) -> bool) {
    match list.iter_mut().find(|c| same(c)) {
        Some(slot) => *slot = cond,
        None => list.push(cond),
    }
}

impl ExplorerQuery {
    pub fn is_empty(&self) -> bool {
        self.units.is_empty() && self.items.is_empty() && self.traits.is_empty() && self.level.is_none()
    }

    /// Adds or replaces the unit condition (a unit appears once). Excluding a unit drops the items
    /// pinned on it: "no Jhin" + "this item on Jhin" matches nothing.
    pub fn put_unit(&mut self, mut cond: UnitCond) {
        cond.min_star = cond.min_star.clamp(1, 3);
        cond.items = cond.items.map(|n| n.min(MAX_ITEMS));
        if cond.excluded {
            self.drop_items_on(&cond.id);
        }
        let id = cond.id.clone();
        put(&mut self.units, cond, |u| u.id == id);
    }

    /// `put_unit` that keeps what an existing wanted condition already asks for and `cond` leaves
    /// open ("2 stars" then "3 items" = both).
    pub fn merge_unit(&mut self, mut cond: UnitCond) {
        if let Some(old) = self.units.iter().find(|u| u.id == cond.id && !u.excluded && !cond.excluded) {
            if cond.min_star <= 1 && !cond.exact_star {
                (cond.min_star, cond.exact_star) = (old.min_star, old.exact_star);
            }
            cond.items = cond.items.or(old.items);
        }
        self.put_unit(cond);
    }

    /// "At least `min_star` stars", any number of items.
    pub fn set_unit(&mut self, id: &str, min_star: u8) {
        self.put_unit(UnitCond::new(id, min_star));
    }

    /// Removes the items pinned on `unit`.
    pub fn drop_items_on(&mut self, unit: &str) {
        self.items.retain(|it| it.on_unit.as_deref() != Some(unit));
    }

    /// Adds or replaces the condition of the same (item, unit) pair.
    pub fn put_item(&mut self, mut cond: ItemCond) {
        cond.count = cond.count.clamp(1, 3);
        let (item, on_unit) = (cond.item.clone(), cond.on_unit.clone());
        put(&mut self.items, cond, |c| c.item == item && c.on_unit == on_unit);
    }

    /// Adds an item condition (1 copy) unless the same (item, unit) pair is already wanted.
    pub fn add_item(&mut self, item: &str, on_unit: Option<&str>) {
        if !self.items.iter().any(|c| !c.excluded && c.item == item && c.on_unit.as_deref() == on_unit) {
            self.set_item_copies(item, on_unit, 1);
        }
    }

    /// Adds or replaces the (item, unit) condition with "at least `count` copies".
    pub fn set_item_copies(&mut self, item: &str, on_unit: Option<&str>, count: u8) {
        self.put_item(ItemCond { item: item.to_string(), on_unit: on_unit.map(str::to_string), count, excluded: false });
    }

    /// Pins a whole item set on `unit`: duplicates become a copy count (2 Deathblades = `-2`).
    pub fn add_item_set(&mut self, unit: &str, items: &[String]) {
        for item in items {
            let copies = items.iter().filter(|i| *i == item).count() as u8;
            self.set_item_copies(item, Some(unit), copies);
        }
    }

    /// Adds or replaces the trait condition (a trait appears once).
    pub fn put_trait(&mut self, mut cond: TraitCond) {
        cond.min_tier = cond.min_tier.clamp(1, MAX_TIER);
        cond.max_tier = cond.max_tier.clamp(cond.min_tier, MAX_TIER);
        let id = cond.id.clone();
        put(&mut self.traits, cond, |t| t.id == id);
    }

    pub fn set_trait(&mut self, id: &str, min_tier: u8, max_tier: u8) {
        self.put_trait(TraitCond { id: id.to_string(), min_tier, max_tier, excluded: false });
    }

    /// The unit whose items / builds are shown: the first one that must be on the board.
    pub fn main_unit(&self) -> Option<&str> {
        self.units.iter().find(|u| !u.excluded).map(|u| u.id.as_str())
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

    /// Every condition of `other` is also one of ours (`other` is an earlier step of this query).
    pub fn contains_all(&self, other: &ExplorerQuery) -> bool {
        other.units.iter().all(|u| self.units.contains(u))
            && other.items.iter().all(|i| self.items.contains(i))
            && other.traits.iter().all(|t| self.traits.contains(t))
            && (other.level.is_none() || other.level == self.level)
    }

    /// A query read from disk: values clamped, duplicates merged, conditions with an impossible id
    /// dropped (ids go into the request URL). `None` when nothing is left.
    pub fn normalized(self) -> Option<ExplorerQuery> {
        let valid = |id: &str| !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        let mut out = ExplorerQuery { level: self.level.filter(|l| (1..=11).contains(l)), ..Default::default() };
        self.units.into_iter().filter(|u| valid(&u.id)).for_each(|u| out.put_unit(u));
        self.items.into_iter().filter(|i| valid(&i.item) && i.on_unit.as_deref().is_none_or(valid)).for_each(|i| out.put_item(i));
        self.traits.into_iter().filter(|t| valid(&t.id)).for_each(|t| out.put_trait(t));
        (!out.is_empty()).then_some(out)
    }

    /// `&key=value` pairs to append to the base filter query. Deterministic order (cache key).
    pub fn params(&self) -> String {
        let not = |excluded: bool| if excluded { "!" } else { "" };
        let mut out = String::new();
        for u in &self.units {
            out.push_str(&unit_param(u, not(u.excluded)));
        }
        for i in &self.items {
            let (not, item, n) = (not(i.excluded), &i.item, i.count.max(1));
            match &i.on_unit {
                Some(unit) => out.push_str(&format!("&unit_item_unique={not}{unit}-1%26{item}-{n}")),
                None => out.push_str(&format!("&item_unique={not}{item}-{n}")),
            }
        }
        for t in &self.traits {
            let tiers: Vec<String> = (t.min_tier..=t.max_tier).map(|n| format!("{}_{n}", t.id)).collect();
            out.push_str(&format!("&trait={}{}", not(t.excluded), tiers.join(",")));
        }
        if let Some(level) = self.level {
            out.push_str(&format!("&level={level}"));
        }
        out
    }
}

/// `unit_unique` without star / item limits, else every accepted (star, item count) pair.
fn unit_param(u: &UnitCond, not: &str) -> String {
    let any = || vec![".*".to_string()];
    let stars: Vec<String> = match (u.exact_star, u.min_star) {
        (true, star) => vec![star.to_string()],
        (false, 0 | 1) => any(),
        (false, star) => (star..=MAX_STAR).map(|s| s.to_string()).collect(),
    };
    let counts: Vec<String> = match u.items {
        None => any(),
        Some(0) => vec!["0".into()],
        Some(n) => (n..=MAX_ITEMS).map(|n| n.to_string()).collect(),
    };
    if u.items.is_none() && stars == any() {
        return format!("&unit_unique={not}{}-1", u.id);
    }
    let pairs: Vec<String> = stars.iter().flat_map(|s| counts.iter().map(move |n| format!("{}-1_{s}_{n}", u.id))).collect();
    format!("&unit_tier_numitems_unique={not}{}", pairs.join(","))
}
