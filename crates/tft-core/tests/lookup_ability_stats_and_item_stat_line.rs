//! Hover-card data from the set lookup: ability text with per-star numbers, base stats, role label
//! and item stat lines (fixture shapes copied from the real TFTSet19 lookup).

use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::meta_snapshot_builder::build_snapshot;
use tft_core::meta_stats_filter::StatsFilter;
use tft_core::metatft_raw_lookup::RawLookup;
use tft_core::metatft_raw_models::RawSources;

fn build(lookup: RawLookup) -> MetaSnapshot {
    build_snapshot(RawSources { lookup, ..Default::default() }, 1, StatsFilter::default())
}

fn fixture_snapshot() -> MetaSnapshot {
    let path = format!("{}/tests/fixtures/lookup_unit_ability_and_item_stats.json", env!("CARGO_MANIFEST_DIR"));
    build(serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap())
}

#[test]
fn ability_has_per_star_numbers_and_no_markup() {
    let a = fixture_snapshot().units["DA_AkaliKDA19"].ability.clone().unwrap();
    assert_eq!(a.name, "Sk8er Gurl");
    // Placeholder 3★ (5999) dropped for the first attribute; real 3★ kept for the second.
    assert_eq!(
        a.desc,
        "Gây 80/120 sát thương. Kẻ địch chịu Tổn Thương 20%.\nSau lần thứ 3 gây 260/390/750.\nTổn Thương: Tăng Sát Thương Gánh Chịu"
    );
    assert!(!a.desc.contains('<') && !a.desc.contains('{'));
}

#[test]
fn footer_resolved_and_hidden_lines_skipped() {
    let a = fixture_snapshot().units["DA_AkaliKDA19"].ability.clone().unwrap();
    assert_eq!(a.footer, vec!["Sát Thương: 70/105 ( SMCK )".to_string()]);
}

#[test]
fn stats_and_role() {
    let u = &fixture_snapshot().units["DA_AkaliKDA19"];
    let s = u.stats.unwrap();
    assert_eq!((s.hp, s.damage, s.armor, s.magic_resist, s.range, s.mana, s.initial_mana), (1200., 60., 60., 60., 1., 45., 0.));
    assert_eq!((s.attack_speed, s.crit_chance), (0.85, 0.25));
    assert_eq!(u.role, "Sát Thủ Vật Lý");
}

#[test]
fn missing_ability_stats_role_are_empty() {
    let u = &fixture_snapshot().units["DA_Bare19"];
    assert!(u.ability.is_none() && u.stats.is_none() && u.role.is_empty());
}

#[test]
fn item_stat_line_joins_known_rows() {
    assert_eq!(fixture_snapshot().items["DA_Bloodthirster"].stat_line, "15% SMCK · 20 Kháng phép");
}

/// Full-lookup sanity check; run with `TFT_LOOKUP_JSON=<path> cargo test -p tft-core -- --ignored`.
#[test]
#[ignore]
fn full_lookup_has_no_markup_left() {
    let path = std::env::var("TFT_LOOKUP_JSON").expect("set TFT_LOOKUP_JSON to a downloaded lookup file");
    let snap = build(serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap());
    let dirty = |s: &str| s.contains('<') || s.contains('{') || s.contains('>') || s.contains('}');
    let mut with_ability = 0;
    for (id, u) in &snap.units {
        if let Some(a) = &u.ability {
            with_ability += 1;
            assert!(!dirty(&a.desc), "{id}: {}", a.desc);
            a.footer.iter().for_each(|f| assert!(!dirty(f), "{id}: {f}"));
        }
    }
    assert!(with_ability > 50, "only {with_ability} abilities");
    snap.items.iter().for_each(|(id, i)| assert!(!dirty(&i.stat_line), "{id}: {}", i.stat_line));
    assert!(snap.items.values().any(|i| !i.stat_line.is_empty()));
}
