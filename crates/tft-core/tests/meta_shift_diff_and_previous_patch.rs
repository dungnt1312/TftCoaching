//! Meta-shift diff (comp matching, thresholds, trends) and the previous-patch store rotation.
//! Snapshots are built in code; the store test is the only one touching `TFT_CACHE_DIR`.

use tft_core::meta_cache_store::save_cached;
use tft_core::meta_shift_diff::{comp_trends, diff_snapshots};
use tft_core::meta_snapshot::{CarryBuild, CompStats, CompTier, EntityStat, MetaComp, MetaSnapshot, SNAPSHOT_FORMAT_VERSION, TraitStat};
use tft_core::previous_patch_snapshot_store::{load_previous_patch, remember_previous_patch};

fn stats(avg: f64) -> CompStats {
    CompStats { games: 1000., avg_place: avg, top4: 0.5, win: 0.1 }
}

fn comp(id: &str, units: &[&str], avg: f64) -> MetaComp {
    MetaComp { id: id.into(), title: format!("title {id}"), units: units.iter().map(|u| u.to_string()).collect(), stats: stats(avg), ..Default::default() }
}

fn snap(patch: &str, set: &str, comps: Vec<MetaComp>) -> MetaSnapshot {
    MetaSnapshot { format_version: SNAPSHOT_FORMAT_VERSION, patch: patch.into(), set_name: set.into(), comps, ..Default::default() }
}

fn entity(id: &str, avg: f64, rate: f64) -> EntityStat {
    EntityStat { id: id.into(), stats: stats(avg), play_rate: rate }
}

#[test]
fn comps_matched_by_id_then_unit_similarity() {
    let prev = snap("19.1b", "S", vec![comp("a", &["1", "2", "3", "4"], 4.5), comp("b", &["5", "6", "7", "8", "9", "10", "11"], 4.0), comp("gone", &["20", "21"], 4.2)]);
    let cur = snap(
        "19.1c",
        "S",
        vec![
            comp("a", &["1", "2", "3", "4"], 4.2),                                  // same id, improved 0.3
            comp("b2", &["5", "6", "7", "8", "9", "10", "12"], 4.4),                // 6/8 = 0.75 -> matches "b", worse 0.4
            comp("fresh", &["30", "31"], 4.0),                                      // no match
        ],
    );
    let shift = diff_snapshots(&cur, &prev);
    assert_eq!(shift.comps_up.len(), 1);
    assert_eq!(shift.comps_up[0].comp_id, "a");
    assert!((shift.comps_up[0].d_avg_place + 0.3).abs() < 1e-9);
    assert_eq!(shift.comps_down.len(), 1);
    assert_eq!(shift.comps_down[0].comp_id, "b2");
    assert_eq!(shift.new_comps, vec!["fresh".to_string()]);
    assert_eq!(shift.gone_comps.len(), 1);
    assert_eq!(shift.gone_comps[0].title, "title gone");
    assert_eq!(shift.gone_comps[0].units, vec!["20".to_string(), "21".to_string()]);
}

#[test]
fn dissimilar_comps_are_not_matched_and_previous_used_once() {
    let prev = snap("19.1b", "S", vec![comp("x", &["1", "2", "3", "4"], 4.0)]);
    // Overlap 2/6 = 0.33 < 0.55 -> new + gone.
    let cur = snap("19.1c", "S", vec![comp("y", &["1", "2", "8", "9"], 4.0)]);
    let shift = diff_snapshots(&cur, &prev);
    assert_eq!(shift.new_comps.len(), 1);
    assert_eq!(shift.gone_comps.len(), 1);
    // Two current comps similar to one previous comp: only one takes it.
    let cur2 = snap("19.1c", "S", vec![comp("p", &["1", "2", "3", "4"], 4.0), comp("q", &["1", "2", "3", "4"], 4.0)]);
    let shift2 = diff_snapshots(&cur2, &prev);
    assert_eq!(shift2.new_comps.len(), 1);
    assert!(shift2.gone_comps.is_empty());
}

#[test]
fn same_id_with_different_units_is_not_the_same_comp() {
    let prev = snap("19.1b", "S", vec![comp("430000", &["1", "2", "3", "4"], 4.0)]);
    let cur = snap("19.1c", "S", vec![comp("430000", &["10", "11", "12", "13"], 3.0)]);
    let shift = diff_snapshots(&cur, &prev);
    assert!(shift.comps_up.is_empty() && shift.comps_down.is_empty());
    assert_eq!(shift.new_comps, vec!["430000".to_string()]);
    assert_eq!(shift.gone_comps.len(), 1);
    // A reused id still pairs with its real counterpart when units are similar (2 swaps of 8 = 0.6).
    let prev = snap("19.1b", "S", vec![comp("430000", &["1", "2", "3", "4", "5", "6", "7", "8"], 4.0)]);
    let cur = snap("19.1c", "S", vec![comp("430000", &["1", "2", "3", "4", "5", "6", "9", "10"], 4.6)]);
    assert_eq!(diff_snapshots(&cur, &prev).comps_down.len(), 1);
}

#[test]
fn similar_units_need_the_same_main_carry_and_each_side_matches_once() {
    let with_carry = |id: &str, carry: &str, units: &[&str], avg: f64| {
        let mut c = comp(id, units, avg);
        c.carries = vec![CarryBuild { unit: carry.into(), items: vec![], avg_place: avg }];
        c
    };
    let units = ["1", "2", "3", "4", "5", "6", "7", "8"];
    let prev = snap("19.1b", "S", vec![with_carry("p", "jhin", &units, 4.0)]);
    // Same board, different main carry: a different comp.
    let cur = snap("19.1c", "S", vec![with_carry("q", "zed", &units, 4.6)]);
    let shift = diff_snapshots(&cur, &prev);
    assert_eq!((shift.new_comps.len(), shift.gone_comps.len()), (1, 1));
    // Same main carry: matched, and the closest current comp wins the single previous comp.
    let cur = snap("19.1c", "S", vec![with_carry("q1", "jhin", &["1", "2", "3", "4", "5", "6", "9", "10"], 4.6), with_carry("q2", "jhin", &units, 4.6)]);
    let shift = diff_snapshots(&cur, &prev);
    assert_eq!(shift.comps_down.len(), 1);
    assert_eq!(shift.comps_down[0].comp_id, "q2");
    assert_eq!(shift.new_comps, vec!["q1".to_string()]);
}

#[test]
fn comp_moves_skip_situational_on_either_side_and_noisy_samples() {
    let mut prev_sit = comp("a", &["1", "2", "3", "4"], 3.0);
    prev_sit.situational = true;
    let prev = snap("19.1b", "S", vec![prev_sit, comp("b", &["5", "6", "7", "8"], 4.0)]);
    let mut cur_sit = comp("b", &["5", "6", "7", "8"], 4.6);
    cur_sit.situational = true;
    let cur = snap("19.1c", "S", vec![comp("a", &["1", "2", "3", "4"], 4.5), cur_sit]);
    let shift = diff_snapshots(&cur, &prev);
    assert!(shift.comps_up.is_empty() && shift.comps_down.is_empty());
    // Tiny samples: a 0.4 swing over 20 games each is within noise (SE ~ 0.72).
    let mut p = comp("c", &["1", "2"], 4.0);
    p.stats.games = 20.;
    let mut c = comp("c", &["1", "2"], 4.4);
    c.stats.games = 20.;
    assert!(diff_snapshots(&snap("19.1c", "S", vec![c]), &snap("19.1b", "S", vec![p])).comps_down.is_empty());
}

#[test]
fn comp_top4_delta_is_hidden_without_top4_data() {
    let mut p = comp("a", &["1", "2"], 4.0);
    p.stats.top4 = 0.;
    let c = comp("a", &["1", "2"], 4.5);
    let shift = diff_snapshots(&snap("19.1c", "S", vec![c.clone()]), &snap("19.1b", "S", vec![p]));
    assert_eq!(shift.comps_down[0].d_top4, None);
    let shift = diff_snapshots(&snap("19.1c", "S", vec![c.clone()]), &snap("19.1b", "S", vec![c]));
    assert!(shift.comps_down.is_empty());
}

#[test]
fn entity_movers_need_statistical_significance() {
    let sized = |id: &str, avg: f64, games: f64| EntityStat { id: id.into(), stats: CompStats { games, avg_place: avg, top4: 0.5, win: 0.1 }, play_rate: 0.05 };
    let mut prev = snap("19.1b", "S", vec![]);
    let mut cur = snap("19.1c", "S", vec![]);
    // 0.3 swing: noise at 100 games each (SE ~ 0.32), real at 1M games each (SE ~ 0.003).
    prev.unit_stats = vec![sized("small", 4.0, 100.), sized("big", 4.0, 1e6), sized("big_tiny", 4.0, 1e6)];
    cur.unit_stats = vec![sized("small", 4.3, 100.), sized("big", 4.3, 1e6), sized("big_tiny", 4.01, 1e6)];
    let shift = diff_snapshots(&cur, &prev);
    let down: Vec<_> = shift.units.worsened.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(down, vec!["big"]); // big_tiny is under the dead zone
}

#[test]
fn entity_movers_ignore_rarely_played_and_track_trait_tiers() {
    let mut prev = snap("19.1b", "S", vec![]);
    let mut cur = snap("19.1c", "S", vec![]);
    prev.unit_stats = vec![entity("u_up", 4.6, 0.05), entity("u_down", 4.0, 0.05), entity("u_rare", 5.0, 0.001), entity("u_flat", 4.5, 0.05)];
    cur.unit_stats = vec![entity("u_up", 4.2, 0.07), entity("u_down", 4.5, 0.04), entity("u_rare", 3.0, 0.05), entity("u_flat", 4.51, 0.05), entity("u_new", 4.0, 0.05)];
    prev.trait_stats = vec![TraitStat { id: "t".into(), tier: 1, stats: stats(4.5), play_rate: 0.1 }, TraitStat { id: "t".into(), tier: 2, stats: stats(4.5), play_rate: 0.1 }];
    cur.trait_stats = vec![TraitStat { id: "t".into(), tier: 1, stats: stats(4.5), play_rate: 0.1 }, TraitStat { id: "t".into(), tier: 2, stats: stats(4.0), play_rate: 0.1 }];
    let shift = diff_snapshots(&cur, &prev);
    let up: Vec<_> = shift.units.improved.iter().map(|m| m.id.as_str()).collect();
    let down: Vec<_> = shift.units.worsened.iter().map(|m| m.id.as_str()).collect();
    // u_rare (0.1% before) and u_new (absent before) are filtered; u_flat is inside the dead zone.
    assert_eq!(up, vec!["u_up"]);
    assert_eq!(down, vec!["u_down"]);
    assert!((shift.units.improved[0].d_play_rate - 0.02).abs() < 1e-9);
    assert_eq!(shift.traits.improved.len(), 1);
    assert_eq!(shift.traits.improved[0].tier, 2);
}

#[test]
fn trends_skip_noise_none_and_situational() {
    let mut comps = vec![comp("up", &["1"], 4.0), comp("up_big", &["2"], 4.0), comp("down", &["3"], 4.0), comp("noise", &["4"], 4.0), comp("none", &["5"], 4.0), comp("sit", &["6"], 4.0)];
    comps[0].trend = Some(-0.1);
    comps[1].trend = Some(-0.3);
    comps[2].trend = Some(0.2);
    comps[3].trend = Some(0.01);
    comps[5].trend = Some(-0.5);
    comps[5].situational = true;
    comps[0].tier = CompTier::A;
    let trends = comp_trends(&snap("19.1c", "S", comps));
    let rising: Vec<_> = trends.rising.iter().map(|t| t.comp_id.as_str()).collect();
    assert_eq!(rising, vec!["up_big", "up"]);
    assert_eq!(trends.falling.len(), 1);
    assert_eq!(trends.falling[0].comp_id, "down");
}

#[test]
fn previous_patch_store_rotation() {
    let dir = std::env::temp_dir().join(format!("tft-prev-patch-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // SAFETY: the only test in this binary that reads/writes the variable.
    unsafe { std::env::set_var("TFT_CACHE_DIR", &dir) };
    let file = dir.join("meta-previous-patch.json");

    let b = snap("19.1b", "TFTSet19", vec![comp("a", &["1"], 4.0)]);
    let c = snap("19.1c", "TFTSet19", vec![comp("a", &["1"], 4.1)]);

    // Nothing cached yet -> nothing remembered.
    remember_previous_patch(&b);
    assert!(!file.exists());
    save_cached(&b).unwrap();

    // Same patch -> no file.
    remember_previous_patch(&b);
    assert!(!file.exists());

    // New patch: the cached (old) snapshot is stored.
    remember_previous_patch(&c);
    assert!(file.exists());
    let loaded = load_previous_patch(&c).expect("previous patch");
    assert_eq!(loaded.patch, "19.1b");
    save_cached(&c).unwrap();

    // Patch order: an older patch (feed flapped back) must not displace the cache as "previous".
    std::fs::remove_file(&file).unwrap();
    remember_previous_patch(&b);
    assert!(!file.exists());
    // Numeric, not lexical, order: 19.10 is newer than 19.9; unparsable names still rotate.
    save_cached(&snap("19.9", "TFTSet19", vec![])).unwrap();
    remember_previous_patch(&snap("19.10", "TFTSet19", vec![]));
    assert!(file.exists());
    std::fs::remove_file(&file).unwrap();
    remember_previous_patch(&snap("19.8", "TFTSet19", vec![]));
    assert!(!file.exists());
    save_cached(&snap("weird", "TFTSet19", vec![])).unwrap();
    remember_previous_patch(&c);
    assert!(file.exists());
    std::fs::remove_file(&file).unwrap();
    save_cached(&c).unwrap();

    // load filters: same patch, other set, old format version.
    assert!(load_previous_patch(&b).is_none());
    assert!(load_previous_patch(&snap("19.1c", "TFTSet20", vec![])).is_none());
    let mut old_format = b.clone();
    old_format.format_version = SNAPSHOT_FORMAT_VERSION + 1;
    std::fs::write(&file, serde_json::to_vec(&old_format).unwrap()).unwrap();
    assert!(load_previous_patch(&c).is_none());
    std::fs::write(&file, b"not json").unwrap();
    assert!(load_previous_patch(&c).is_none());

    // New set deletes the file.
    std::fs::write(&file, serde_json::to_vec(&b).unwrap()).unwrap();
    remember_previous_patch(&snap("20.1", "TFTSet20", vec![]));
    assert!(!file.exists());
    let _ = std::fs::remove_dir_all(&dir);
}
