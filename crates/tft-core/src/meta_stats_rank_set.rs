//! Ranks of MetaTFT's rank filter: any subset of Unknown, Iron … Challenger (MetaTFT's checkbox
//! list), stored as a bit set. Serialized as a list; the old single "rank floor" value of caches
//! written before ("Platinum" = Platinum and above) still loads.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Rank {
    Unknown,
    Iron,
    Bronze,
    Silver,
    Gold,
    Platinum,
    Emerald,
    Diamond,
    Master,
    Grandmaster,
    Challenger,
}

impl Rank {
    /// Low to high, Unknown first (MetaTFT's menu order).
    pub const ALL: [Rank; 11] = [
        Rank::Unknown,
        Rank::Iron,
        Rank::Bronze,
        Rank::Silver,
        Rank::Gold,
        Rank::Platinum,
        Rank::Emerald,
        Rank::Diamond,
        Rank::Master,
        Rank::Grandmaster,
        Rank::Challenger,
    ];

    /// The API's name (`rank=` values, `games` rows).
    pub fn api(self) -> &'static str {
        match self {
            Rank::Unknown => "RANKUNKNOWN",
            Rank::Iron => "IRON",
            Rank::Bronze => "BRONZE",
            Rank::Silver => "SILVER",
            Rank::Gold => "GOLD",
            Rank::Platinum => "PLATINUM",
            Rank::Emerald => "EMERALD",
            Rank::Diamond => "DIAMOND",
            Rank::Master => "MASTER",
            Rank::Grandmaster => "GRANDMASTER",
            Rank::Challenger => "CHALLENGER",
        }
    }

    pub fn from_api(name: &str) -> Option<Rank> {
        Rank::ALL.into_iter().find(|r| r.api() == name)
    }

    pub fn label(self) -> &'static str {
        match self {
            Rank::Unknown => "Chưa rõ",
            Rank::Iron => "Sắt",
            Rank::Bronze => "Đồng",
            Rank::Silver => "Bạc",
            Rank::Gold => "Vàng",
            Rank::Platinum => "Bạch Kim",
            Rank::Emerald => "Lục Bảo",
            Rank::Diamond => "Kim Cương",
            Rank::Master => "Cao Thủ",
            Rank::Grandmaster => "Đại Cao Thủ",
            Rank::Challenger => "Thách Đấu",
        }
    }

    /// Emblem file tier (`rank_emblem_cache`), none for Unknown.
    pub fn emblem(self) -> Option<&'static str> {
        match self {
            Rank::Unknown => None,
            Rank::Iron => Some("iron"),
            Rank::Bronze => Some("bronze"),
            Rank::Silver => Some("silver"),
            Rank::Gold => Some("gold"),
            Rank::Platinum => Some("platinum"),
            Rank::Emerald => Some("emerald"),
            Rank::Diamond => Some("diamond"),
            Rank::Master => Some("master"),
            Rank::Grandmaster => Some("grandmaster"),
            Rank::Challenger => Some("challenger"),
        }
    }

    fn bit(self) -> u16 {
        1 << (self as u16)
    }
}

/// A non-empty set of ranks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RankSet(u16);

impl Default for RankSet {
    /// MetaTFT's default: Platinum and above.
    fn default() -> Self {
        RankSet::from_floor(Rank::Platinum)
    }
}

impl RankSet {
    /// `floor` and every rank above it (Unknown is never "above").
    pub fn from_floor(floor: Rank) -> RankSet {
        RankSet(Rank::ALL.into_iter().filter(|r| *r != Rank::Unknown && *r >= floor).fold(0, |m, r| m | r.bit()))
    }

    /// Just this rank.
    pub fn only(rank: Rank) -> RankSet {
        RankSet(rank.bit())
    }

    pub fn all() -> RankSet {
        RankSet(Rank::ALL.into_iter().fold(0, |m, r| m | r.bit()))
    }

    pub fn contains(self, rank: Rank) -> bool {
        self.0 & rank.bit() != 0
    }

    pub fn ranks(self) -> impl Iterator<Item = Rank> {
        Rank::ALL.into_iter().filter(move |r| self.contains(r.to_owned()))
    }

    /// Adds / removes one rank; removing the last one is refused (an empty filter means nothing).
    pub fn toggled(self, rank: Rank) -> RankSet {
        let next = RankSet(self.0 ^ rank.bit());
        if next.0 == 0 { self } else { next }
    }

    /// `rank=` value: API names in alphabetical order, like MetaTFT (stable cache keys).
    pub fn param(self) -> String {
        let mut names: Vec<&str> = self.ranks().map(Rank::api).collect();
        names.sort_unstable();
        names.join(",")
    }

    /// Lowest rank when the set is "that rank and everything above" (Unknown ignored), else None.
    pub fn floor(self) -> Option<Rank> {
        let lowest = self.ranks().find(|r| *r != Rank::Unknown)?;
        let without_unknown = RankSet(self.0 & !Rank::Unknown.bit());
        (without_unknown == RankSet::from_floor(lowest)).then_some(lowest)
    }

    /// "Mọi rank" (the full set only), "Sắt+" (Iron and above, no Unknown), "Bạch Kim+", "Kim Cương", "3 rank".
    pub fn label(self) -> String {
        let count = self.ranks().count();
        match self.floor() {
            Some(Rank::Iron) if self == RankSet::all() => "Mọi rank".into(),
            Some(Rank::Challenger) if count == 1 => Rank::Challenger.label().into(),
            Some(floor) if floor != Rank::Challenger && !self.contains(Rank::Unknown) => format!("{}+", floor.label()),
            _ if count == 1 => self.ranks().next().map(Rank::label).unwrap_or_default().into(),
            _ => format!("{count} rank"),
        }
    }
}

impl Serialize for RankSet {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(self.ranks())
    }
}

/// Before the checkbox list the filter stored one floor ("Platinum" = Platinum+, "All" = Iron+).
#[derive(Deserialize)]
#[serde(untagged)]
enum RankSetRepr {
    List(Vec<Rank>),
    Floor(String),
}

impl<'de> Deserialize<'de> for RankSet {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(match RankSetRepr::deserialize(d)? {
            RankSetRepr::List(list) => {
                let set = list.into_iter().fold(0, |m, r| m | r.bit());
                if set == 0 { RankSet::default() } else { RankSet(set) }
            }
            RankSetRepr::Floor(name) => match name.as_str() {
                "All" => RankSet::from_floor(Rank::Iron),
                "Gold" => RankSet::from_floor(Rank::Gold),
                "Emerald" => RankSet::from_floor(Rank::Emerald),
                "Diamond" => RankSet::from_floor(Rank::Diamond),
                "Master" => RankSet::from_floor(Rank::Master),
                _ => RankSet::default(),
            },
        })
    }
}
