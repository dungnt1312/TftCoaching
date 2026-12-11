//! Shop odds + "how likely do I roll this champion" maths for the Tools page. Pure, deterministic,
//! no snapshot dependency (callers pass champion counts per cost).
//!
//! PER-SET DATA: the two tables below (`SHOP_ODDS`, `POOL_COPIES`) are the only hard-coded,
//! season-dependent numbers. MetaTFT's lookup JSON has `poolCount` per champion (verified 30/25/18/10/9
//! for Set 19) but no shop odds, and `UnitInfo` does not carry it, so both live here. Update them
//! when a new set changes the rates (source for Set 19: esportstales.com champion-pool article).

/// Shops show 5 champion slots.
pub const SHOP_SLOTS: usize = 5;
/// Gold per reroll.
pub const ROLL_COST: u32 = 2;
/// Highest level in the odds table.
pub const MAX_LEVEL: usize = 10;
/// Copies per champion for cost 1..=5 (shared by all 8 players). PER-SET constant.
pub const POOL_COPIES: [u32; 5] = [30, 25, 18, 10, 9];
/// Shop odds in percent, `SHOP_ODDS[level - 1][cost - 1]`. PER-SET constant (Set 19).
pub const SHOP_ODDS: [[u8; 5]; MAX_LEVEL] = [
    [100, 0, 0, 0, 0],
    [100, 0, 0, 0, 0],
    [75, 25, 0, 0, 0],
    [55, 30, 15, 0, 0],
    [45, 33, 20, 2, 0],
    [30, 40, 25, 5, 0],
    [16, 30, 43, 10, 1],
    [15, 20, 32, 30, 3],
    [10, 17, 25, 33, 15],
    [5, 10, 20, 40, 25],
];

/// Odds (0..=1) that a shop slot is of `cost` (1..=5) at `level` (1..=10); 0 when out of range.
pub fn slot_odds(level: usize, cost: usize) -> f64 {
    if !(1..=MAX_LEVEL).contains(&level) || !(1..=5).contains(&cost) {
        return 0.0;
    }
    f64::from(SHOP_ODDS[level - 1][cost - 1]) / 100.0
}

/// What is left of the pool for the champion being hunted.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RollScenario {
    /// Player level 1..=10.
    pub level: usize,
    /// Champion cost 1..=5.
    pub cost: usize,
    /// Distinct champions of that cost in the set.
    pub champs_of_cost: u32,
    /// Copies of the target I hold (out of the pool).
    pub mine: u32,
    /// Copies of the target other players hold.
    pub others: u32,
    /// Copies of OTHER same-cost champions that left the pool.
    pub other_taken: u32,
    /// Gold spent on rerolls.
    pub gold: u32,
}

/// Result of [`roll_distribution`].
#[derive(Debug, Clone, PartialEq)]
pub struct RollOutcome {
    /// `dist[k]` = P(exactly k new copies seen); the last bucket is "k or more".
    pub dist: Vec<f64>,
    pub rolls: u32,
}

/// Cap of tracked new copies: 3★ needs 9 copies in total.
const MAX_TRACKED: usize = 9;

impl RollOutcome {
    /// P(at least `n` new copies); `n = 0` is 1.
    pub fn at_least(&self, n: u32) -> f64 {
        let n = (n as usize).min(self.dist.len());
        self.dist[n..].iter().sum::<f64>().min(1.0)
    }

    pub fn expected(&self) -> f64 {
        self.dist.iter().enumerate().map(|(k, p)| k as f64 * p).sum()
    }
}

/// Chance to complete a unit holding `have` copies by rolling: P(total copies >= `total`).
pub fn complete_chance(outcome: &RollOutcome, have: u32, total: u32) -> f64 {
    outcome.at_least(total.saturating_sub(have))
}

/// Exact distribution of copies of the target found in `gold / 2` shops, buying every copy seen.
/// A shop fills its 5 slots one by one without replacement: slot chance = tier odds x
/// (target left) / (tier pool left); target copies already shown in this shop and bought earlier
/// are removed from both. Other champions shown in the same shop are ignored (tiny effect).
pub fn roll_distribution(s: &RollScenario) -> RollOutcome {
    let rolls = s.gold / ROLL_COST;
    let odds = slot_odds(s.level, s.cost);
    let target_total = POOL_COPIES.get(s.cost.wrapping_sub(1)).copied().unwrap_or(0);
    let removed = s.mine + s.others;
    let target_left0 = target_total.saturating_sub(removed);
    // Other champions cannot have taken the target's own copies: pool >= target copies left.
    let tier_pool = (s.champs_of_cost * target_total).saturating_sub(removed + s.other_taken).max(target_left0);
    let mut dist = vec![0.0; MAX_TRACKED + 1];
    dist[0] = 1.0;
    for _ in 0..rolls {
        let mut next = vec![0.0; MAX_TRACKED + 1];
        for (k, &pk) in dist.iter().enumerate().filter(|(_, p)| **p > 0.0) {
            // shown[x] = P(x copies in this shop | k already bought)
            let mut shown = [0.0f64; SHOP_SLOTS + 1];
            shown[0] = 1.0;
            for _slot in 0..SHOP_SLOTS {
                let mut after = [0.0f64; SHOP_SLOTS + 1];
                for (x, &px) in shown.iter().enumerate().filter(|(_, p)| **p > 0.0) {
                    let gone = (k + x) as u32;
                    let (t, pool) = (target_left0.saturating_sub(gone), tier_pool.saturating_sub(gone));
                    let p = if t == 0 || pool == 0 { 0.0 } else { (odds * f64::from(t) / f64::from(pool)).clamp(0.0, 1.0) };
                    after[x] += px * (1.0 - p);
                    if x < SHOP_SLOTS {
                        after[x + 1] += px * p;
                    }
                }
                shown = after;
            }
            for (x, px) in shown.iter().enumerate() {
                next[(k + x).min(MAX_TRACKED)] += pk * px;
            }
        }
        dist = next;
    }
    RollOutcome { dist, rolls }
}

/// Pool size per cost 1..=5 for the odds table: `champs[c - 1]` champions x copies.
pub fn tier_pool_sizes(champs: [u32; 5]) -> [u32; 5] {
    std::array::from_fn(|i| champs[i] * POOL_COPIES[i])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base(gold: u32) -> RollScenario {
        RollScenario { level: 1, cost: 1, champs_of_cost: 15, mine: 0, others: 0, other_taken: 0, gold }
    }

    #[test]
    fn odds_rows_sum_to_100() {
        for (i, row) in SHOP_ODDS.iter().enumerate() {
            assert_eq!(row.iter().map(|&v| u32::from(v)).sum::<u32>(), 100, "level {}", i + 1);
        }
    }

    #[test]
    fn zero_gold_means_nothing_seen() {
        let o = roll_distribution(&base(1));
        assert_eq!(o.rolls, 0);
        assert!((o.at_least(1)).abs() < 1e-12);
    }

    #[test]
    fn one_shop_none_chance_matches_hand_calc() {
        // Level 1: every slot is cost 1, p = 30/450 = 1/15 while no copy has shown. P(none) = (14/15)^5.
        let o = roll_distribution(&base(2));
        let none = (14.0f64 / 15.0).powi(5);
        assert!((o.dist[0] - none).abs() < 1e-12);
        assert!((o.at_least(1) - (1.0 - none)).abs() < 1e-12);
    }

    #[test]
    fn one_shop_exactly_one_chance_matches_hand_calc() {
        // Exactly one copy shown first at slot j (j earlier misses), the rest miss with a copy gone.
        let o = roll_distribution(&base(2));
        let (miss, hit_p) = (14.0f64 / 15.0, 1.0 / 15.0);
        let mut want = 0.0;
        for j in 0..5 {
            let after_miss: f64 = 1.0 - 29.0 / 449.0;
            want += miss.powi(j) * hit_p * after_miss.powi(4 - j);
        }
        assert!((o.dist[1] - want).abs() < 1e-12, "{} vs {}", o.dist[1], want);
    }

    #[test]
    fn distribution_sums_to_one() {
        let o = roll_distribution(&RollScenario { level: 7, cost: 3, champs_of_cost: 16, mine: 2, others: 3, other_taken: 10, gold: 60 });
        assert!((o.dist.iter().sum::<f64>() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn monotonic_in_gold_and_zero_when_tier_unreachable() {
        let mk = |gold| roll_distribution(&RollScenario { level: 8, cost: 4, champs_of_cost: 22, mine: 0, others: 0, other_taken: 0, gold }).at_least(1);
        assert!(mk(10) < mk(20) && mk(20) < mk(50));
        let none = roll_distribution(&RollScenario { level: 3, cost: 5, champs_of_cost: 19, mine: 0, others: 0, other_taken: 0, gold: 100 });
        assert_eq!(none.at_least(1), 0.0);
    }

    #[test]
    fn contested_pool_lowers_chance() {
        let free = roll_distribution(&RollScenario { level: 8, cost: 4, champs_of_cost: 22, mine: 0, others: 0, other_taken: 0, gold: 40 });
        let hot = roll_distribution(&RollScenario { level: 8, cost: 4, champs_of_cost: 22, mine: 3, others: 5, other_taken: 0, gold: 40 });
        assert!(hot.at_least(1) < free.at_least(1));
        // Everything taken: impossible.
        let gone = roll_distribution(&RollScenario { level: 8, cost: 4, champs_of_cost: 22, mine: 4, others: 6, other_taken: 0, gold: 40 });
        assert_eq!(gone.at_least(1), 0.0);
    }

    #[test]
    fn expected_copies_close_to_slot_model() {
        // Level 9, 5-cost, 19 champs: per slot p = 0.15 / 19 ~ 0.00789; 25 shops x 5 slots.
        let o = roll_distribution(&RollScenario { level: 9, cost: 5, champs_of_cost: 19, mine: 0, others: 0, other_taken: 0, gold: 50 });
        let approx = 25.0 * 5.0 * 0.15 / 19.0;
        // Buying copies depletes the 9-copy target a little faster than the pool: slightly below.
        assert!(o.expected() < approx && o.expected() > approx * 0.9, "{} vs {approx}", o.expected());
    }

    #[test]
    fn complete_chance_accounts_for_held_copies() {
        let o = roll_distribution(&base(20));
        assert!((complete_chance(&o, 3, 3) - 1.0).abs() < 1e-12);
        assert!((complete_chance(&o, 1, 3) - o.at_least(2)).abs() < 1e-12);
    }

    #[test]
    fn oversized_taken_keeps_probabilities_valid() {
        // level 10, 4-cost, 13 champions (pool 130), mine=3, others taken=125: pool < copies left.
        let s = RollScenario { level: 10, cost: 4, champs_of_cost: 13, mine: 3, others: 0, other_taken: 125, gold: 50 };
        let o = roll_distribution(&s);
        assert!(o.dist.iter().all(|p| (0.0..=1.0).contains(p)), "{:?}", o.dist);
        assert!((o.dist.iter().sum::<f64>() - 1.0).abs() < 1e-9);
        assert!(o.expected() >= 0.0);
    }
}
