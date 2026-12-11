//! Descriptions keep their numbers: MetaTFT's `<TFTCurveTable row=.. column=.. format=../>` tags
//! are replaced by values from `curveValues` / `curveTable` (shapes copied from the real
//! TFTSet19 lookup), and traits get one filled-in effect line per breakpoint.

use tft_core::meta_snapshot::{MetaSnapshot, SNAPSHOT_FORMAT_VERSION};
use tft_core::meta_snapshot_builder::{build_snapshot, plain_text};
use tft_core::meta_stats_filter::StatsFilter;
use tft_core::metatft_raw_models::RawSources;

fn snapshot() -> MetaSnapshot {
    let path = format!("{}/tests/fixtures/lookup_curves.json", env!("CARGO_MANIFEST_DIR"));
    let lookup = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    build_snapshot(RawSources { lookup, ..Default::default() }, 1, StatsFilter::default())
}

#[test]
fn augment_gets_its_number_and_loses_markup() {
    let s = snapshot();
    assert_eq!(s.augments["DA_AdvancedLoan"].desc, "Nhận 24 Vàng. Nâng cấp bị giảm.");
}

#[test]
fn item_percent_formats_are_scaled() {
    let s = snapshot();
    assert_eq!(s.items["DA_ChaliceOfPower"].desc, "Ban 25% Sức Mạnh Phép Thuật và 1 Hồi Năng Lượng trong 2 ô.");
    assert_eq!(s.items["DA_Zeke"].desc, "Tăng 33% Tốc Độ Đánh, giảm 5% sát thương.");
}

#[test]
fn trait_effects_per_breakpoint_with_stat_labels() {
    let t = &snapshot().traits["DA_Bodyguard19"];
    assert_eq!(t.breakpoints, vec![2, 4, 6]);
    assert_eq!(
        t.effects,
        vec![(2, "22 Giáp/Kháng phép".to_string()), (4, "55 Giáp/Kháng phép".to_string()), (6, "105 Giáp/Kháng phép".to_string())]
    );
    assert!(t.desc.contains("nhận 15 Giáp và Kháng Phép"), "{}", t.desc);
}

#[test]
fn trait_effects_interpolate_skip_empty_and_keep_plain_lines() {
    let t = &snapshot().traits["DA_Arcanist19"];
    // ArcanistAP has no column 1: interpolated between [0,0] and [3,0.75].
    assert_eq!(t.effects, vec![(2, "12% SMPT, 25% SMPT cho Pháp Sư".to_string()), (6, "Triệu hồi Thần Tượng.".to_string())]);
}

#[test]
fn unknown_rows_and_placeholders_vanish() {
    let t = &snapshot().traits["DA_Solo19"];
    assert_eq!(t.desc, "Đánh cắp 5% Sức Mạnh Công Kích.");
    assert!(t.effects.is_empty());
}

#[test]
fn plain_text_without_curves_drops_tags_only() {
    assert_eq!(plain_text("A <TFTCurveTable row=\"X\"/> B <b>bold</> {x.y}\r\nC"), "A B bold C");
}

#[test]
fn snapshot_format_was_bumped_for_effects() {
    assert!(SNAPSHOT_FORMAT_VERSION >= 4);
    assert_eq!(snapshot().format_version, SNAPSHOT_FORMAT_VERSION);
}
