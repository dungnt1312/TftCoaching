//! Comp detail parsing against a trimmed real MetaTFT `comp_details` response (Set 19, comp
//! 430000, captured 2026-12-10), plus URL building, board layout and lenient-parsing checks.

use tft_core::comp_details::{cell_row_col, cluster_of, comp_details_url, parse_comp_details, CompDetails};

fn fixture() -> CompDetails {
    let path = format!("{}/tests/fixtures/comp_details_430000.json", env!("CARGO_MANIFEST_DIR"));
    parse_comp_details("430000", &std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn url_derives_cluster_from_comp_id() {
    assert_eq!(cluster_of("430000"), "430");
    assert_eq!(cluster_of("430053"), "430");
    assert_eq!(cluster_of("5100012"), "5100");
    assert_eq!(cluster_of("123"), "123");
    assert_eq!(
        comp_details_url("430000"),
        "https://api-hc.metatft.com/tft-comps-api/comp_details?comp=430000&cluster_id=430"
    );
}

#[test]
fn parses_overview_sections() {
    let d = fixture();
    assert_eq!(d.games, 425566.);
    assert!((d.avg_place - 4.2089).abs() < 1e-9);
    assert_eq!(d.trends.len(), 8);
    assert_eq!(d.trends[0].day, "12-03");
    // Sorted by level; string levels ("10") parsed.
    let levels: Vec<u8> = d.final_levels.iter().map(|l| l.level).collect();
    assert_eq!(levels, vec![6, 7, 8, 9, 10]);
    // Level 4 has no stage/round and is dropped.
    assert_eq!(d.level_timings.first().map(|t| (t.level, t.stage_round.as_str())), Some((5, "2-5")));
    assert_eq!(d.level_timings.iter().find(|t| t.level == 8).unwrap().stage_round, "4-2");
}

#[test]
fn parses_units_builds_and_options() {
    let d = fixture();
    assert_eq!(d.units[0].unit, "DA_Thresh19");
    assert!(d.units.windows(2).all(|w| w[0].play_rate >= w[1].play_rate));
    assert_eq!(d.units[0].stars.iter().map(|s| s.star).collect::<Vec<_>>(), vec![1, 2, 3]);

    let jhin = &d.builds["DA_Jhin19"];
    assert!(jhin.len() <= 4 && jhin.len() >= 2);
    assert_eq!(jhin[0].items.len(), 3);
    // No duplicate item sets per unit.
    let mut sets: Vec<Vec<String>> = jhin.iter().map(|b| { let mut i = b.items.clone(); i.sort(); i }).collect();
    sets.sort();
    sets.dedup();
    assert_eq!(sets.len(), jhin.len());

    let nine = &d.options[&9];
    assert!(nine.len() <= 8 && nine[0].units.len() >= 8);
    assert!(nine[0].traits.iter().any(|(t, tier)| t == "DA_Jazz19" && *tier == 2));
    assert!(d.options.contains_key(&7) && d.options.contains_key(&11));

    let early5 = &d.early[&5];
    assert!(early5[0].win_rate > 0. && early5[0].win_rate <= 1.);
    assert!(early5.windows(2).all(|w| w[0].games >= w[1].games));
}

#[test]
fn parses_traits_ranks_and_counters() {
    let d = fixture();
    assert_eq!(d.traits[0].trait_id, "DA_Virtuosos19");
    assert_eq!(d.traits[0].levels.iter().map(|l| l.tier).collect::<Vec<_>>(), vec![1, 2, 3]);
    // Lowest rank first (RANKUNKNOWN sorts below IRON).
    assert_eq!(d.ranks.first().unwrap().rank, "RANKUNKNOWN");
    assert_eq!(d.ranks.last().unwrap().rank, "GRANDMASTER");
    // The comp itself is never its own counter; worst match-up first.
    assert!(d.counters.iter().all(|c| c.against != "430000"));
    assert_eq!(d.counters[0].against, "430023");
    assert!(d.counters.windows(2).all(|w| w[0].place_change >= w[1].place_change));
}

#[test]
fn board_layout_puts_tanks_in_the_front_row_and_carries_in_the_back() {
    let d = fixture();
    // MetaTFT numbers rows from the back: cells 22-28 are the front row.
    assert_eq!(cell_row_col(1), (0, 0));
    assert_eq!(cell_row_col(25), (3, 3));
    assert_eq!(d.board_rows(), 4);
    let units: Vec<String> = ["DA_Thresh19", "DA_Jhin19", "DA_Lucian19", "DA_Vladimir19", "DA_Missing19"].map(String::from).to_vec();
    let (placed, unplaced) = d.board_layout(&units);
    let row = |u: &str| cell_row_col(placed.iter().find(|p| p.unit == u).unwrap().cell).0;
    assert_eq!(row("DA_Thresh19"), 3);
    assert_eq!(row("DA_Jhin19"), 0);
    assert_eq!(unplaced, vec!["DA_Missing19".to_string()]);
    // No two units share a hex.
    let mut cells: Vec<u8> = placed.iter().map(|p| p.cell).collect();
    cells.sort();
    cells.dedup();
    assert_eq!(cells.len(), placed.len());
}

#[test]
fn missing_sections_degrade_to_empty() {
    let d = parse_comp_details("1", r#"{"results":{"final_levels":null,"options":null,"overall":{"count":5,"avg":null}}}"#).unwrap();
    assert_eq!(d.games, 5.);
    assert!(d.final_levels.is_empty() && d.options.is_empty() && d.units.is_empty() && d.counters.is_empty());
    assert_eq!(d.board_rows(), 1);
    assert!(parse_comp_details("1", "{}").is_ok());
    assert!(parse_comp_details("1", "not json").is_err());
}

#[test]
fn parses_pro_guides_from_trimmed_fixture() {
    let path = format!("{}/tests/fixtures/comp_details_pro_guides.json", env!("CARGO_MANIFEST_DIR"));
    let d = parse_comp_details("430002", &std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(d.pro_guides.len(), 2);
    let g = &d.pro_guides[0];
    assert_eq!(g.author, "Sologesang#EUW");
    assert_eq!(g.title, "VAYNE > Lvl 8 push");
    assert_eq!(g.updated, "2026-12-10");
    assert_eq!(g.unlocks, ["Vayne (lvl 7)", "Zac (lvl 7)", "Pyke (lvl 7 & 85 gold)"]);
    assert!(g.notes.iter().all(|n| !n.to_lowercase().starts_with("unlocks")));
    assert!(g.notes.iter().any(|n| n.starts_with("How to HARD FORCE Vayne")));
    // Board ordered by cell; Zac (cell 3) first, with 3 items.
    assert_eq!(g.board[0].unit, "DA_Zac19");
    assert_eq!(g.board[0].items.len(), 3);
    // Augment-only variations are dropped; repeated unlock lines are not repeated in variations.
    assert!(!g.variations.is_empty() && g.variations.len() <= 2);
    assert!(g.variations.iter().all(|v| !v.units.is_empty() || !v.notes.is_empty()));
}

#[test]
fn comp_without_pro_comps_has_no_guides() {
    assert!(fixture().pro_guides.is_empty());
}

#[test]
fn average_rerolls_per_level_is_rerolls_over_matches() {
    let json = r#"{"results":{"rerolls":{"6":{"rerolls":1000,"matches":20},"7":{"rerolls":-5,"matches":10},"8":{"rerolls":9,"matches":0}}}}"#;
    let d = parse_comp_details("1", json).unwrap();
    assert_eq!(d.avg_rerolls.get(&6), Some(&50.));
    // Negative bookkeeping noise clamps to 0; levels without matches are absent.
    assert_eq!(d.avg_rerolls.get(&7), Some(&0.));
    assert!(!d.avg_rerolls.contains_key(&8));
}

#[test]
fn recommended_augments_come_from_pro_guide_tier_lists() {
    let path = format!("{}/tests/fixtures/comp_details_pro_augments.json", env!("CARGO_MANIFEST_DIR"));
    let d = parse_comp_details("430001", &std::fs::read_to_string(path).unwrap()).unwrap();
    let list: Vec<(&str, &str)> = d.augments.iter().map(|a| (a.id.as_str(), a.tier.as_str())).collect();
    // Featured first, then S (first-seen order, duplicates merged), A, B; the gods list is ignored.
    assert_eq!(
        list,
        [
            ("DA_Glitterbomb19_RerollExe", "★"),
            ("DA_FlowingTears", "S"),
            ("DA_BigGrabBag", "S"),
            ("DA_HoldTheLine", "S"),
            ("DA_WandOverflow", "S"),
            ("DA_SmallGrabBag", "A"),
            ("DA_Cloning", "B"),
        ]
    );
    // The augment tier list is not a unit variation of the guide.
    assert_eq!(d.pro_guides[0].variations.len(), 1);
    // A guide whose only content is an augment list is still kept.
    assert_eq!(d.pro_guides.len(), 2);
}

#[test]
fn comp_without_guides_has_no_recommended_augments() {
    assert!(fixture().augments.is_empty());
}
