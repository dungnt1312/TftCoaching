//! Set mechanic "mở khóa tướng": unlock level + conditions from the lookup (shapes copied from the
//! real TFTSet19 lookup), markup stripped, manual fallback, and units without one stay `None`.

use serde_json::json;
use tft_core::meta_snapshot::MetaSnapshot;
use tft_core::meta_snapshot_builder::build_snapshot;
use tft_core::meta_stats_filter::StatsFilter;
use tft_core::metatft_raw_models::RawSources;

fn build(units: serde_json::Value) -> MetaSnapshot {
    let lookup = serde_json::from_value(json!({ "units": units })).expect("lookup");
    build_snapshot(RawSources { lookup, ..Default::default() }, 1, StatsFilter::default())
}

#[test]
fn parses_level_and_conditions() {
    let s = build(json!([
        {"apiName": "DA_Pyke19", "name": "Pyke", "cost": 5, "unlock": {
            "levelRequired": 7,
            "manual_conditions": "Có 85 Vàng trở lên khi kết thúc giao tranh.",
            "conditions": [{"apiName": "DA_Pyke19_Unlock", "text": "Có 85 Vàng trở lên khi kết thúc giao tranh.", "RequiredValue": 85}]
        }},
        {"apiName": "DA_BaronNashor19", "name": "Baron", "cost": 7, "unlock": {
            "conditions": [
                {"text": "Thu thập tất cả 5 thành viên của nhóm nhạc Baron."},
                {"text": "Gây 60000 sát thương bằng <img id=\"Icon.X\"/> Malzahar mạnh nhất của bạn."}
            ]
        }},
        {"apiName": "DA_Kobuko19", "name": "Kobuko", "cost": 1, "unlock": {"manual_conditions": "Ziggs 2 sao có 1 trang bị", "conditions": [{"text": ""}]}},
        {"apiName": "DA_Ahri19", "name": "Ahri", "cost": 3}
    ]));
    let pyke = s.units["DA_Pyke19"].unlock.clone().expect("pyke unlock");
    assert_eq!(pyke.level_required, Some(7));
    assert_eq!(pyke.conditions, vec!["Có 85 Vàng trở lên khi kết thúc giao tranh.".to_string()]);
    assert_eq!(pyke.summary(), "Cấp 7+ · Có 85 Vàng trở lên khi kết thúc giao tranh.");

    let baron = s.units["DA_BaronNashor19"].unlock.clone().unwrap();
    assert_eq!(baron.level_required, None);
    assert_eq!(baron.conditions[1], "Gây 60000 sát thương bằng Malzahar mạnh nhất của bạn.");

    // Empty condition text → the manual summary is used.
    assert_eq!(s.units["DA_Kobuko19"].unlock.as_ref().unwrap().conditions, vec!["Ziggs 2 sao có 1 trang bị".to_string()]);
    assert_eq!(s.units["DA_Ahri19"].unlock, None);
}
