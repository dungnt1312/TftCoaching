use tft_core::metatft_leaderboard_client::parse_ladder;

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
