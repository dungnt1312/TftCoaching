//! Riot Team Planner ids from the lookup (`codeValue`; shapes and numbers copied from the real
//! TFTSet19 lookup): every asset name of a unit gets its id, forms without one borrow it from
//! the champion of the same name, and the snapshot's units encode to a Team Planner code.

use serde_json::json;
use tft_core::meta_snapshot_builder::build_snapshot;
use tft_core::meta_stats_filter::StatsFilter;
use tft_core::metatft_raw_models::RawSources;
use tft_core::riot_team_planner_code::code_for_units;

#[test]
fn planner_codes_reach_every_form_of_a_champion() {
    let lookup = serde_json::from_value(json!({ "units": [
        {"apiName": "DA_19_Ahri", "assetNames": ["DA_Ahri19"], "name": "Ahri", "cost": 4, "code": "3e9", "codeValue": 1001},
        {"apiName": "DA_Kennen19", "assetNames": ["DA_Kennen19", "DA_Kennen19_HeroAugment_Override"], "name": "Kennen", "cost": 1, "codeValue": 1039},
        {"apiName": "DA_Nidalee19", "assetNames": ["DA_Nidalee19"], "name": "Nidalee", "cost": 5, "codeValue": 1053},
        {"apiName": "TFT19_Nidalee_Cougar", "assetNames": ["DA_Nidalee19_Cougar"], "name": "Nidalee", "cost": 5},
        {"apiName": "DA_AkaliKDA19", "assetNames": ["DA_AkaliKDA19"], "name": "Akali", "cost": 5, "codeValue": 1004},
        {"apiName": "DA_Akali_TrueDamage19", "assetNames": ["DA_Akali_TrueDamage19"], "name": "Akali", "cost": 5, "codeValue": 1002},
        {"apiName": "DA_Akali19_Clone", "assetNames": ["DA_Akali19_Clone"], "name": "Akali", "cost": 5},
        {"apiName": "TFT_BlueGolem", "assetNames": ["DA_Golem"], "name": "Golem", "cost": 0, "codeValue": null},
        {"apiName": "DA_Broken19", "assetNames": ["DA_Broken19"], "name": "Broken", "cost": 1, "codeValue": 99999}
    ]}))
    .expect("lookup");
    let s = build_snapshot(RawSources { lookup, ..Default::default() }, 1, StatsFilter::default());
    let code = |id: &str| s.units[id].planner_code;

    assert_eq!(code("DA_Ahri19"), Some(1001));
    assert_eq!(code("DA_19_Ahri"), Some(1001), "api name alias");
    assert_eq!(code("DA_Kennen19_HeroAugment_Override"), Some(1039));
    assert_eq!(code("DA_Nidalee19_Cougar"), Some(1053), "borrowed from the champion of the same name");
    assert_eq!((code("DA_AkaliKDA19"), code("DA_Akali_TrueDamage19")), (Some(1004), Some(1002)));
    assert_eq!(code("DA_Akali19_Clone"), None, "two ids for one name: no guess");
    assert_eq!(code("DA_Golem"), None);
    assert_eq!(code("DA_Broken19"), None, "does not fit a slot");

    let units: Vec<String> = ["DA_Ahri19", "DA_Kennen19", "DA_Nidalee19_Cougar"].iter().map(|u| u.to_string()).collect();
    // The snapshot has no set name without comps data; the code needs one.
    assert_eq!(code_for_units(&s, &units), None);
    let s = tft_core::meta_snapshot::MetaSnapshot { set_name: "TFTSet19".into(), ..s };
    assert_eq!(code_for_units(&s, &units).as_deref(), Some("023e940f41d000000000000000000000TFTSet19"));
}
