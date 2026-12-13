//! AI chat core: provider settings, the OpenAI wire format, the tools over a tiny snapshot, and a
//! full tool round-trip against a local fake provider (tiny_http; no real LLM, no MetaTFT).

use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use tft_core::llm_chat_agent_loop::run_chat_turn;
use tft_core::llm_chat_protocol::{assistant_reply, prune_old_images, user_message};
use tft_core::llm_chat_tool_player::{PlayerContext, player_history_json, resolve_player};
use tft_core::llm_chat_tools::ChatTools;
use tft_core::llm_provider_settings::LlmSettings;
use tft_core::meta_snapshot::*;
use tft_core::player_profile::{MatchUnit, PlayerMatch, PlayerProfile};

fn item(name: &str, kind: ItemKind, recipe: &[&str]) -> ItemInfo {
    ItemInfo { name: name.into(), kind, recipe: recipe.iter().map(|r| r.to_string()).collect(), ..Default::default() }
}

/// Comp A (carry a1 wants Vô Cực Kiếm = Kiếm B.F. + Găng Đấu Tập), comp B (carry b1 wants
/// Cuồng Đao = Cung Gỗ + Gậy Quá Khổ); one augment in MetaTFT's "S" list.
fn snapshot() -> MetaSnapshot {
    let comp = |id: &str, title: &str, carry: &str, item: &str, avg: f64| MetaComp {
        id: id.into(),
        title: title.into(),
        units: vec![carry.into()],
        carries: vec![CarryBuild { unit: carry.into(), items: vec![item.into()], avg_place: avg }],
        stats: CompStats { games: 100., avg_place: avg, top4: 0.6, win: 0.2 },
        ..Default::default()
    };
    let units = HashMap::from([
        ("a1".to_string(), UnitInfo { name: "Jhin".into(), cost: 4, traits: vec!["t".into()], ..Default::default() }),
        ("b1".to_string(), UnitInfo { name: "Kog'Maw".into(), cost: 4, traits: vec!["t".into()], ..Default::default() }),
    ]);
    let items = HashMap::from([
        ("TFT_Item_BFSword".to_string(), item("Kiếm B.F.", ItemKind::Component, &[])),
        ("TFT_Item_SparringGloves".to_string(), item("Găng Đấu Tập", ItemKind::Component, &[])),
        ("TFT_Item_RecurveBow".to_string(), item("Cung Gỗ", ItemKind::Component, &[])),
        ("TFT_Item_NeedlesslyLargeRod".to_string(), item("Gậy Quá Khổ", ItemKind::Component, &[])),
        ("ie".to_string(), item("Vô Cực Kiếm", ItemKind::Completed, &["TFT_Item_BFSword", "TFT_Item_SparringGloves"])),
        ("guinsoo".to_string(), item("Cuồng Đao Guinsoo", ItemKind::Completed, &["TFT_Item_RecurveBow", "TFT_Item_NeedlesslyLargeRod"])),
    ]);
    let augments = HashMap::from([("DA_Aug_Rich".to_string(), AugmentInfo { name: "Giàu Sụ".into(), desc: "Nhận 10 vàng.".into(), ..Default::default() })]);
    MetaSnapshot {
        set_name: "TFTSet19".into(),
        patch: "19.1".into(),
        comps: vec![comp("A", "Cổ Điển Jhin", "a1", "ie", 3.9), comp("B", "Kog'Maw Cuồng Nộ", "b1", "guinsoo", 4.4)],
        units,
        items,
        augments,
        augment_tiers: vec![AugmentTier { label: "S".into(), color: String::new(), augments: vec!["DA_Aug_Rich".into()] }],
        ..Default::default()
    }
}

fn tools(owner: &str) -> ChatTools {
    ChatTools::new(Arc::new(snapshot()), PlayerContext { owner_riot_id: owner.into(), region: "VN2".into() })
}

#[test]
fn api_key_never_travels_over_plain_http_to_another_host() {
    let s = |url: &str| LlmSettings { base_url: url.into(), model: "m".into(), api_key: "k".into(), ..Default::default() };
    assert!(s("https://api.openai.com/v1").key_transport_is_safe());
    assert!(s("http://localhost:11434/v1").key_transport_is_safe());
    assert!(s("http://[::1]:8080/v1").key_transport_is_safe());
    assert!(!s("http://192.168.1.5:11434/v1").key_transport_is_safe());
    assert!(!s("http://localhost.evil.com/v1").key_transport_is_safe());
    // reqwest (WHATWG URL) reads these as http://192.168.1.5/ and http://evil.com/ too.
    assert!(!s("http:/192.168.1.5:11434/v1").key_transport_is_safe());
    assert!(!s("http:192.168.1.5/v1").key_transport_is_safe());
    assert!(!s("http:\\\\evil.com\\v1").key_transport_is_safe());
    assert!(s("HTTP://LOCALHOST:1234/v1").key_transport_is_safe());
    assert!(!format!("{:?}", s("https://x/v1")).contains("\"k\""), "Debug never prints the key");
    assert_eq!(s("https://api.openai.com/v1/").endpoint(), "https://api.openai.com/v1/chat/completions");
    assert_eq!(s("http://localhost:11434/v1/chat/completions").endpoint(), "http://localhost:11434/v1/chat/completions");
    assert!(!LlmSettings { model: String::new(), ..s("http://x/v1") }.is_configured());
}

#[test]
fn wire_format_tool_calls_images_and_filters() {
    let call = json!({"id": "c1", "type": "function", "function": {"name": "list_meta_comps", "arguments": "{}"}});
    let (msg, finish) = assistant_reply(&json!({"choices": [{"finish_reason": "tool_calls", "message": {"content": "", "tool_calls": [call]}}]})).unwrap();
    assert_eq!(finish, "tool_calls");
    assert_eq!(msg["content"], Value::Null, "empty text next to tool calls is sent back as null");
    assert_eq!(msg["tool_calls"][0]["id"], "c1");
    assert!(assistant_reply(&json!({"choices": [{"finish_reason": "content_filter", "message": {"content": "x"}}]})).is_err());
    assert!(assistant_reply(&json!({"choices": []})).is_err());

    let img = vec!["data:image/jpeg;base64,AAA".to_string()];
    let history = vec![user_message("một", &img), user_message("hai", &img), user_message("ba", &img)];
    let pruned = prune_old_images(&history);
    assert!(pruned[0]["content"].is_string(), "oldest image dropped: {}", pruned[0]);
    assert!(pruned[0]["content"].as_str().unwrap().starts_with("một"));
    assert_eq!(pruned[2]["content"][1]["image_url"]["url"], img[0]);
    assert!(pruned[1]["content"].is_array());

    let long = "x".repeat(5000);
    let tool = |id: &str| json!({"role": "tool", "tool_call_id": id, "content": long.clone()});
    let convo = vec![user_message("a", &[]), tool("old"), user_message("b", &[]), tool("new")];
    let shrunk = tft_core::llm_chat_protocol::shrink_old_tool_results(&convo);
    assert!(shrunk[1]["content"].as_str().unwrap().ends_with("[đã rút gọn]"), "earlier turn's tool result cut");
    assert_eq!(shrunk[3]["content"].as_str().unwrap().len(), 5000, "current turn's tool result kept whole");
}

#[test]
fn tools_answer_from_the_snapshot_with_vietnamese_or_english_names() {
    let t = tools("Me#VN2");
    let found = t.run("find_comps_for_components", &json!({"components": ["Kiếm B.F.", "Sparring Gloves"]})).unwrap();
    assert_eq!(found["comps_ranked_by_fit_and_strength"][0]["name"], "Cổ Điển Jhin");
    assert_eq!(found["craftable_items"][0], "Vô Cực Kiếm");
    assert!(found["comps_ranked_by_fit_and_strength"][0]["craftable_for_carries"][0].as_str().unwrap().contains("Jhin"));
    let err = format!("{:#}", t.run("find_comps_for_components", &json!({"components": ["xyz"]})).unwrap_err());
    assert!(err.contains("Kiếm B.F."), "lists valid components: {err}");

    let aug = t.run("lookup_game_entities", &json!({"names": ["giau su"], "kind": "augment"})).unwrap();
    assert_eq!(aug["results"][0]["name"], "Giàu Sụ");
    assert_eq!(aug["results"][0]["metatft_curated_tier"], "S");
    let text = aug.to_string();
    assert!(!text.contains("avg_place") && !text.contains("win_rate"), "no augment placement/win stats: {text}");

    let details = t.run("get_comp_details", &json!({"name": "jhin"})).unwrap();
    assert_eq!(details["carry_builds"][0]["items"][0], "Vô Cực Kiếm");
    assert!(t.run("nope", &json!({})).is_err());
    let defs = t.definitions().to_string();
    assert!(defs.contains("Găng Đấu Tập"), "component names are offered as an enum");
}

#[test]
fn player_argument_maps_to_owner_or_a_riot_id() {
    let ctx = PlayerContext { owner_riot_id: "Me#VN2".into(), region: "vn2".into() };
    assert_eq!(resolve_player(&ctx, "me", None).unwrap().1, "Me#VN2");
    assert_eq!(resolve_player(&ctx, "YBY1#VN2", Some("kr")).unwrap().0, "KR");
    assert_eq!(resolve_player(&ctx, "YBY1#YBY2", Some("NA")).unwrap(), ("NA1".to_string(), "YBY1#YBY2".to_string()), "server names people type");
    assert_eq!(resolve_player(&ctx, "x#1", Some("euw")).unwrap().0, "EUW1");
    assert_eq!(resolve_player(&ctx, " YBY1 ", None).unwrap(), ("VN2".to_string(), "YBY1".to_string()), "bare name → searched");
    assert!(resolve_player(&PlayerContext::default(), "me", None).is_err(), "unknown owner → ask for the Riot ID");
}

#[test]
fn bare_names_are_found_with_the_metatft_search() {
    use tft_core::llm_chat_tool_player::{SearchPick, pick_searched_player};
    use tft_core::player_search::{parse_search, search_url};
    assert_eq!(search_url("YBY1").unwrap().as_str(), "https://api.metatft.com/public/search/YBY1%23");
    let json = r#"{"data":[
        {"region":"vn2","riot_id":"Yby1#206","rating":"EMERALD III 75 LP","rating_num_played":168},
        {"region":"kr","riot_id":"YBY1#KR1","rating":null,"rating_num_played":null},
        {"region":"vn2","riot_id":"YBY12#1","rating":"GOLD I","rating_num_played":3}]}"#;
    let hits = parse_search(json, "yby1").unwrap();
    assert_eq!(hits.len(), 2, "only exact names (case-insensitive), not YBY12");
    assert_eq!((hits[0].region.as_str(), hits[0].games), ("VN2", 168));
    match pick_searched_player(hits.clone(), "VN2") {
        Some(SearchPick::One(h)) => assert_eq!(h.riot_id, "Yby1#206", "the only one in the owner's region"),
        _ => panic!("expected one"),
    }
    assert!(matches!(pick_searched_player(hits.clone(), "EUW1"), Some(SearchPick::Many(_))), "none local → all namesakes to choose from");
    assert!(pick_searched_player(Vec::new(), "VN2").is_none());
}

#[test]
fn history_json_names_units_and_items() {
    let s = snapshot();
    let m = PlayerMatch { placement: 2, queue_id: 1100, level: 8, units: vec![MatchUnit { id: "a1".into(), stars: 2, items: vec!["ie".into()] }], ..Default::default() };
    let p = PlayerProfile { riot_id: "YBY1#VN2".into(), rank_text: "MASTER I".into(), matches: vec![m], ..Default::default() };
    let out = player_history_json(&s, &p, 10);
    assert_eq!(out["riot_id"], "YBY1#VN2");
    assert_eq!(out["recent_matches_newest_first"][0]["units"][0], "Jhin ★★ [Vô Cực Kiếm]");
    assert_eq!(out["recent_matches_newest_first"][0]["meta_comp"], "Cổ Điển Jhin");
    assert!(!out.to_string().contains("comp_id"));
}

/// Fake provider: first answer asks for a tool, the second (after the tool result) answers in text.
fn start_provider(seen: Arc<Mutex<Vec<(String, Value)>>>) -> String {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let addr = format!("http://{}", server.server_addr().to_ip().unwrap());
    std::thread::spawn(move || {
        for mut request in server.incoming_requests() {
            let mut body = String::new();
            let _ = request.as_reader().read_to_string(&mut body);
            let auth = request.headers().iter().find(|h| h.field.equiv("Authorization")).map(|h| h.value.to_string()).unwrap_or_default();
            let body: Value = serde_json::from_str(&body).unwrap();
            let first = seen.lock().unwrap().is_empty();
            seen.lock().unwrap().push((auth, body));
            let reply = if first {
                json!({"choices": [{"finish_reason": "tool_calls", "message": {"role": "assistant", "content": "", "tool_calls": [
                    {"id": "call_1", "type": "function", "function": {"name": "find_comps_for_components", "arguments": "{\"components\":[\"Kiếm B.F.\",\"Găng Đấu Tập\"]}"}}]}}]})
            } else {
                json!({"choices": [{"finish_reason": "stop", "message": {"role": "assistant", "content": "Chơi **Cổ Điển Jhin**."}}]})
            };
            let _ = request.respond(tiny_http::Response::from_string(reply.to_string()));
        }
    });
    addr
}

#[test]
fn chat_turn_runs_the_tool_and_returns_the_answer() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let base = start_provider(seen.clone());
    let settings = LlmSettings { base_url: format!("{base}/v1"), model: "m".into(), api_key: "test-key".into(), ..Default::default() };
    let steps = Mutex::new(Vec::new());
    let history = vec![user_message("Kiếm + Găng chơi gì?", &[])];
    let turn = run_chat_turn(&settings, &tools(""), &history, &|s| steps.lock().unwrap().push(s), &AtomicBool::new(false)).unwrap();

    assert_eq!(turn.answer, "Chơi **Cổ Điển Jhin**.");
    assert_eq!(turn.new_messages.len(), 3, "assistant tool call, tool result, final answer");
    assert_eq!(turn.new_messages[1]["role"], "tool");
    assert_eq!(turn.new_messages[1]["tool_call_id"], "call_1");
    assert_eq!(steps.lock().unwrap()[0], "Tìm đội hình cho: Kiếm B.F., Găng Đấu Tập");
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 2);
    assert_eq!(seen[0].0, "Bearer test-key");
    assert_eq!(seen[0].1["messages"][0]["role"], "system");
    assert!(seen[0].1["tools"].as_array().is_some_and(|t| t.len() == tools("").registry().names().len()));
    let second = seen[1].1["messages"].to_string();
    assert!(second.contains("Cổ Điển Jhin") && second.contains("call_1"), "tool result is sent back: {second}");
}

#[test]
fn screenshots_become_small_jpeg_data_urls() {
    let big = image::RgbImage::from_pixel(3000, 1000, image::Rgb([10, 20, 200]));
    let mut png = Vec::new();
    image::DynamicImage::ImageRgb8(big).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    let encoded = tft_core::chat_image_encoding::encode_chat_image(&png).unwrap();
    let url = &encoded.data_url;
    assert!(url.starts_with("data:image/jpeg;base64,"));
    use base64::Engine as _;
    let jpeg = base64::engine::general_purpose::STANDARD.decode(&url["data:image/jpeg;base64,".len()..]).unwrap();
    assert_eq!(jpeg, encoded.jpeg);
    let back = image::load_from_memory(&jpeg).unwrap();
    assert_eq!((back.width(), back.height()), (1568, 523), "long edge capped, aspect kept");
    assert!(tft_core::chat_image_encoding::encode_chat_image(b"not an image").is_err());
}

/// Manual check against the owner's real provider + cached meta:
/// `cargo test -p tft-core --test llm_chat_requests -- --ignored --nocapture`
/// (`TFT_CHAT_Q` overrides the question).
#[test]
#[ignore = "calls the owner's real LLM provider"]
fn live_chat_turn() {
    let settings = tft_core::llm_provider_settings::load_llm_settings();
    let snap = tft_core::meta_cache_store::load_cached().expect("open the app once to cache the meta");
    let last = tft_core::player_profile::load_last_search();
    let owner = if settings.owner_riot_id.is_empty() { last.as_ref().map(|l| l.1.clone()).unwrap_or_default() } else { settings.owner_riot_id.clone() };
    let region = last.map(|l| l.0).unwrap_or_else(|| "VN2".into());
    let tools = ChatTools::new(Arc::new(snap), PlayerContext { owner_riot_id: owner, region });
    let q = std::env::var("TFT_CHAT_Q").unwrap_or_else(|_| "Khởi đầu có Kiếm B.F., Cung Gỗ và Giáp Lưới thì nên chơi hướng nào?".into());
    let turn = run_chat_turn(&settings, &tools, &[user_message(&q, &[])], &|s| println!("… {s}"), &AtomicBool::new(false)).unwrap();
    println!("\n{}", turn.answer);
}

#[test]
fn registry_tools_have_unique_names_object_schemas_and_labels() {
    let t = tools("Me#VN2");
    let names = t.registry().names();
    let mut unique = names.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), names.len(), "tool names are unique: {names:?}");
    for def in t.definitions().as_array().unwrap() {
        assert_eq!(def["type"], "function");
        assert_eq!(def["function"]["parameters"]["type"], "object", "{def}");
        assert!(!def["function"]["description"].as_str().unwrap().is_empty());
    }
    for name in ["suggest_comps_for_board", "get_entity_stats", "get_meta_shift", "search_players"] {
        assert!(names.contains(&name), "{name} registered");
    }
    assert_eq!(t.step_label("unknown_tool", &json!({})), "Chạy công cụ unknown_tool");
}

#[test]
fn board_and_stats_tools_read_the_snapshot() {
    let mut s = snapshot();
    s.unit_stats = vec![EntityStat { id: "a1".into(), stats: CompStats { games: 50., avg_place: 3.5, top4: 0.6, win: 0.2 }, play_rate: 0.3 }];
    let t = ChatTools::new(Arc::new(s), PlayerContext::default());
    let board = t
        .run("suggest_comps_for_board", &json!({"units": [{"name": "Jhin", "star": 2, "items": ["Vô Cực Kiếm"]}, {"name": "Ai Đó"}], "stage": "3-2"}))
        .unwrap();
    assert_eq!(board["closest_comps"][0]["name"], "Cổ Điển Jhin");
    assert_eq!(board["closest_comps"][0]["have_units"][0], "Jhin");
    assert_eq!(board["not_recognized"][0], "Ai Đó");
    let stats = t.run("get_entity_stats", &json!({"kind": "champion", "names": ["jhin"]})).unwrap();
    assert_eq!(stats["results"][0]["rows"][0]["avg_place"], 3.5);
    assert!(t.run("get_entity_stats", &json!({"kind": "augment"})).is_err(), "no augment stats");
    let shift = t.run("get_meta_shift", &json!({})).unwrap();
    assert!(shift["in_patch_rising"].is_array());
}

/// A key pasted into the Base URL (`user:pass@`, `?key=`) must not show up in any chat error.
#[test]
fn chat_errors_never_show_the_base_url_path_query_or_credentials() {
    let body = json!({"model": "m", "messages": []});
    let check = |base_url: String, what: &str| {
        let settings = LlmSettings { base_url, model: "m".into(), ..Default::default() };
        let err = format!("{:#}", tft_core::llm_chat_protocol::post_chat(&settings, &body).unwrap_err());
        assert!(!err.contains("pass-secret") && !err.contains("sk-in-query") && !err.contains("/v1"), "{what}: {err}");
        err
    };
    // Nothing listens on port 9: connection error.
    let refused = check("http://user:pass-secret@127.0.0.1:9/v1?key=sk-in-query".into(), "connect");
    assert!(refused.contains("http://127.0.0.1:9"), "{refused}");

    // A server that answers with something that is not JSON, then with an HTTP error.
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let port = server.server_addr().to_ip().unwrap().port();
    std::thread::spawn(move || {
        for (i, request) in server.incoming_requests().enumerate() {
            let response = if i == 0 { tiny_http::Response::from_string("<html>") } else { tiny_http::Response::from_string(r#"{"error":{"message":"bad model"}}"#).with_status_code(400) };
            let _ = request.respond(response);
        }
    });
    let base = format!("http://user:pass-secret@127.0.0.1:{port}/v1?key=sk-in-query");
    check(base.clone(), "not json");
    assert!(check(base, "http error").contains("bad model"));
}

#[test]
fn a_cancelled_turn_sends_nothing() {
    let settings = LlmSettings { base_url: "http://127.0.0.1:9/v1".into(), model: "m".into(), ..Default::default() };
    let err = run_chat_turn(&settings, &tools(""), &[user_message("x", &[])], &|_| {}, &AtomicBool::new(true)).unwrap_err();
    assert_eq!(err.to_string(), tft_core::llm_chat_agent_loop::CANCELLED);
}
