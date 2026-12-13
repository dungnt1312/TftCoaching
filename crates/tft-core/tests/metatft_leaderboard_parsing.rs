use tft_core::metatft_leaderboard_client::{RankCutoff, RawCutoffs, cutoffs_of, parse_ladder};

#[test]
fn pro_rows_carry_name_and_server_and_may_be_unranked() {
    let json = r#"{"data":[
      {"riot_id":"test one#T1","summoner_region":"kr","pro_name":"Pro One","rating":"CHALLENGER I 900 LP","rank":1,"stats":{"num_played":10,"place_sum":40,"wins":2}},
      {"riot_id":"test two#T2","summoner_region":"la2","pro_name":"Pro Two","rating":null,"rank":2,"stats":null}]}"#;
    let rows = parse_ladder(json).unwrap();
    assert_eq!((rows[0].pro_name.as_str(), rows[0].region.as_str()), ("Pro One", "KR"));
    assert_eq!((rows[1].rating_text.as_str(), rows[1].games), ("", 0));
}

#[test]
fn cutoffs_are_read_per_server_and_need_both_thresholds() {
    let rows: Vec<RawCutoffs> = serde_json::from_str(
        r#"[{"region":"vn2","challenger_threshold":700,"grandmaster_threshold":350,"challenger_size":34,"grandmaster_size":115,"master_size":680,"timestamp":"2026-01-01T00:00:00Z"},
            {"region":"kr","challenger_threshold":null,"grandmaster_threshold":200}]"#,
    )
    .unwrap();
    let c = cutoffs_of(&rows, "VN2").unwrap();
    assert_eq!((c.challenger, c.grandmaster), (RankCutoff { lp: 700, players: 34 }, RankCutoff { lp: 350, players: 115 }));
    assert_eq!(cutoffs_of(&rows, "KR"), None);
    assert_eq!(cutoffs_of(&rows, "EUW1"), None);
}

fn fixture() -> String {
    std::fs::read_to_string(format!("{}/tests/fixtures/metatft_leaderboard_vn2_sample.json", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

#[test]
fn parses_rows_sorted_by_rank_and_skips_nameless() {
    let rows = parse_ladder(&fixture()).unwrap();
    assert_eq!(rows.len(), 5, "row without riot_id is dropped");
    assert!(rows.windows(2).all(|w| w[0].rank <= w[1].rank));
    assert_eq!(rows[0].rank, 1);
    assert!(rows[0].rating_text.starts_with("CHALLENGER"));
    assert!(rows[0].riot_id.contains('#'));
}

#[test]
fn computes_avg_place_and_win_pct() {
    let rows = parse_ladder(&fixture()).unwrap();
    let first = &rows[0];
    assert_eq!((first.games, first.wins, first.place_sum), (172, 48, 599));
    assert!((first.avg_place().unwrap() - 3.482).abs() < 0.001);
    assert!((first.win_pct().unwrap() - 27.9).abs() < 0.05);
}

#[test]
fn no_games_gives_no_averages_and_bad_json_errors() {
    let rows = parse_ladder(r#"{"data":[{"riot_id":"a#1","rank":2}]}"#).unwrap();
    assert_eq!(rows[0].avg_place(), None);
    assert_eq!(rows[0].win_pct(), None);
    assert!(parse_ladder("<html>").is_err());
    assert!(parse_ladder("{}").unwrap().is_empty());
}
