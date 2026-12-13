//! The rank / time window the meta stats are computed over (MetaTFT's filter bar). Changing it
//! triggers a refetch; the cache remembers which filter its stats belong to.

pub use crate::meta_stats_rank_set::{Rank, RankSet};
use serde::{Deserialize, Serialize};

/// Quick "X and above" choices (the stats pages' compact filter bar).
pub const RANK_FLOOR_PRESETS: [Rank; 6] = [Rank::Iron, Rank::Gold, Rank::Platinum, Rank::Emerald, Rank::Diamond, Rank::Master];

/// Game mode of the stats (MetaTFT queue ids).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Queue {
    #[default]
    Ranked,
    DoubleUp,
}

impl Queue {
    pub const ALL: [Queue; 2] = [Queue::Ranked, Queue::DoubleUp];

    pub fn id(self) -> u32 {
        match self {
            Queue::Ranked => 1100,
            Queue::DoubleUp => 1160,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Queue::Ranked => "Xếp hạng",
            Queue::DoubleUp => "Song Đấu",
        }
    }
}

/// Which patch the stats cover: MetaTFT's moving "current" or a named one like "19.1b".
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PatchChoice {
    #[default]
    Current,
    Specific(String),
}

impl PatchChoice {
    /// `patch=` (+ `b_patch=`) query part, MetaTFT's format: "19.1b" → `patch=19.1&b_patch=b`
    /// (`patch=19.1b` is silently ignored by the API and answers with the current patch).
    pub fn query_part(&self) -> String {
        match self {
            PatchChoice::Current => "patch=current".into(),
            PatchChoice::Specific(name) => {
                let (version, b) = split_patch(name);
                format!("patch={version}&b_patch={b}")
            }
        }
    }
}

/// "19.1b" → ("19.1", "b"); "19.1" → ("19.1", "").
pub fn split_patch(name: &str) -> (&str, &str) {
    let cut = name.trim_end_matches(|c: char| c.is_ascii_alphabetic()).len();
    name.split_at(cut)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatsFilter {
    /// Ranks included (MetaTFT's checkbox list); old caches stored one floor, still readable.
    pub rank: RankSet,
    /// 1-7 days of the chosen patch.
    pub days: u8,
    /// Missing in caches written before the queue / patch pickers existed.
    #[serde(default)]
    pub queue: Queue,
    #[serde(default)]
    pub patch: PatchChoice,
}

impl Default for StatsFilter {
    fn default() -> Self {
        Self { rank: RankSet::default(), days: 3, queue: Queue::Ranked, patch: PatchChoice::Current }
    }
}

impl StatsFilter {
    pub const DAY_CHOICES: [u8; 7] = [1, 2, 3, 4, 5, 6, 7];

    /// `queue=1100&patch=current&days=3&rank=...&permit_filter_adjustment=true`. Like MetaTFT, Double
    /// Up has no rank filter (its games carry no rank).
    pub fn query(&self) -> String {
        match self.queue {
            Queue::Ranked => format!("queue={}&{}&days={}&rank={}&permit_filter_adjustment=true", self.queue.id(), self.patch.query_part(), self.days, self.rank.param()),
            _ => self.query_all_ranks(),
        }
    }

    /// `query()` without the rank filter (for a split by rank).
    pub fn query_all_ranks(&self) -> String {
        format!("queue={}&{}&days={}&permit_filter_adjustment=true", self.queue.id(), self.patch.query_part(), self.days)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_query_is_unchanged_from_before() {
        assert_eq!(
            StatsFilter::default().query(),
            "queue=1100&patch=current&days=3&rank=CHALLENGER,DIAMOND,EMERALD,GRANDMASTER,MASTER,PLATINUM&permit_filter_adjustment=true"
        );
    }

    #[test]
    fn patch_goes_out_as_version_and_b_letter_and_double_up_has_no_rank() {
        let f = StatsFilter { queue: Queue::DoubleUp, patch: PatchChoice::Specific("19.1b".into()), days: 7, rank: RankSet::from_floor(Rank::Master) };
        assert_eq!(f.query(), "queue=1160&patch=19.1&b_patch=b&days=7&permit_filter_adjustment=true");
        let f = StatsFilter { queue: Queue::Ranked, ..f };
        assert_eq!(f.query(), "queue=1100&patch=19.1&b_patch=b&days=7&rank=CHALLENGER,GRANDMASTER,MASTER&permit_filter_adjustment=true");
        assert_eq!(split_patch("19.1"), ("19.1", ""));
    }

    #[test]
    fn old_cache_without_queue_and_patch_still_loads() {
        let f: StatsFilter = serde_json::from_str(r#"{"rank":"Gold","days":7}"#).unwrap();
        assert_eq!(f, StatsFilter { rank: RankSet::from_floor(Rank::Gold), days: 7, ..StatsFilter::default() });
        let all: StatsFilter = serde_json::from_str(r#"{"rank":"All","days":3}"#).unwrap();
        // The old "All" floor was Iron and above without Unknown: not the full set.
        assert_eq!(all.rank.label(), "Sắt+");
    }

    #[test]
    fn new_filter_round_trips() {
        let rank = RankSet::from_floor(Rank::Diamond).toggled(Rank::Unknown);
        let f = StatsFilter { queue: Queue::DoubleUp, patch: PatchChoice::Specific("19.1b".into()), rank, ..StatsFilter::default() };
        let back: StatsFilter = serde_json::from_str(&serde_json::to_string(&f).unwrap()).unwrap();
        assert_eq!(back, f);
    }

    #[test]
    fn rank_set_labels_and_toggles() {
        let plat = RankSet::default();
        assert_eq!(plat.label(), "Bạch Kim+");
        assert_eq!(plat.floor(), Some(Rank::Platinum));
        let custom = plat.toggled(Rank::Emerald);
        assert_eq!((custom.floor(), custom.label().as_str()), (None, "5 rank"));
        assert_eq!(RankSet::from_floor(Rank::Gold).toggled(Rank::Unknown).label(), "8 rank");
        let one = RankSet::from_floor(Rank::Challenger);
        assert_eq!(one.toggled(Rank::Challenger), one, "the last rank cannot be removed");
        assert_eq!(one.toggled(Rank::Gold).toggled(Rank::Challenger).label(), "Vàng");
        assert_eq!(RankSet::all().param().split(',').count(), 11);
        assert_eq!(one.toggled(Rank::Unknown).label(), "2 rank", "Challenger + unknown is not just Challenger");
        assert_eq!(RankSet::only(Rank::Unknown).label(), "Chưa rõ");
    }
}
