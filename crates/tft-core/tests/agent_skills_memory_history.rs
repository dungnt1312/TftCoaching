//! The AI chat's own files: skills (seeded defaults, write/overwrite/delete, slugs), memory
//! (dedupe, forget) and saved conversations (images dropped, list order, bad ids refused), plus
//! the self-improvement tools and the system prompt that lists both. Isolated `TFT_CACHE_DIR`.

use serde_json::json;
use std::sync::Arc;
use tft_core::agent_memory_store::{forget_memory, load_memories, save_memory};
use tft_core::agent_skills_store::{delete_skill, list_skills, read_skill, skill_slug, write_skill};
use tft_core::chat_history_store::{Conversation, StoredEntry, list_conversations, load_conversation, save_conversation, title_from};
use tft_core::llm_chat_protocol::user_message;
use tft_core::llm_chat_tool_player::PlayerContext;
use tft_core::llm_chat_tools::ChatTools;
use tft_core::meta_snapshot::MetaSnapshot;

#[test]
fn skills_memory_and_history_round_trip() {
    let dir = std::env::temp_dir().join(format!("tft-agent-store-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // SAFETY: set once, before anything in this test binary reads it.
    unsafe { std::env::set_var("TFT_CACHE_DIR", &dir) };

    // Skills: defaults seeded once, the agent writes / overwrites, deleted defaults stay deleted.
    let defaults = list_skills();
    assert!(defaults.iter().any(|s| s.name == "chon-loi"), "{defaults:?}");
    assert_eq!(skill_slug("Chọn Lõi 3-2!").as_deref(), Some("chon-loi-3-2"));
    assert!(skill_slug("../..").is_none() || !skill_slug("../..").unwrap().contains('.'));
    let slug = write_skill("Xếp vị trí", "Khi anh hỏi đặt tướng ở đâu.", "1. Tank hàng đầu.").unwrap();
    assert_eq!(slug, "xep-vi-tri");
    write_skill("xep-vi-tri", "Khi anh hỏi đặt tướng ở đâu.", "1. Tank hàng đầu.\n2. Carry góc.").unwrap();
    assert!(read_skill("xep-vi-tri").unwrap().content.contains("Carry góc"));
    assert!(write_skill("x", "", "y").is_err(), "description required");
    delete_skill("chon-loi");
    assert!(read_skill("chon-loi").is_none(), "a deleted default is not reseeded");

    // Memory: dedupe and forget.
    let a = save_memory("Anh muốn lên Kim Cương mùa này").unwrap();
    assert_eq!(save_memory("anh muốn lên kim cương mùa này").unwrap().id, a.id, "same text not duplicated");
    let b = save_memory("Anh thích chơi đội Jhin").unwrap();
    assert!(forget_memory(a.id).unwrap());
    assert!(!forget_memory(a.id).unwrap());
    assert_eq!(load_memories().iter().map(|m| m.id).collect::<Vec<_>>(), vec![b.id]);
    assert!(save_memory(&"x".repeat(400)).is_err());

    // The prompt lists skills and memories; the tools write them.
    let tools = ChatTools::new(Arc::new(MetaSnapshot::default()), PlayerContext::default());
    let prompt = tools.system_prompt();
    assert!(prompt.contains("xep-vi-tri") && prompt.contains(&format!("[{}] Anh thích chơi đội Jhin", b.id)), "{prompt}");
    tools.run("save_memory", &json!({"text": "Bạn của anh: YBY1#YBY2 (NA1)"})).unwrap();
    assert!(load_memories().iter().any(|m| m.text.contains("YBY1#YBY2")));
    tools.run("write_skill", &json!({"name": "doc-anh", "description": "Đọc ảnh bàn cờ.", "content": "Đọc sao tướng."})).unwrap();
    assert_eq!(tools.run("read_skill", &json!({"name": "doc-anh"})).unwrap()["content"], "Đọc sao tướng.");
    assert!(tools.run("read_skill", &json!({"name": "khong-co"})).is_err());

    // History: images are not stored, newest first, bad ids refused.
    assert_eq!(title_from("\n  Khởi đầu Kiếm + Cung chơi gì?\nthêm"), "Khởi đầu Kiếm + Cung chơi gì?");
    let img = vec!["data:image/jpeg;base64,AAAA".to_string()];
    let older = Conversation { id: "100".into(), title: "cũ".into(), updated_ms: 100, ..Default::default() };
    let newer = Conversation {
        id: "200".into(),
        title: "mới".into(),
        updated_ms: 200,
        messages: vec![user_message("chọn lõi nào?", &img), json!({"role": "assistant", "content": "**Giàu Sụ**"})],
        entries: vec![StoredEntry::User { text: "chọn lõi nào?".into(), images: 1 }, StoredEntry::Assistant("**Giàu Sụ**".into())],
    };
    save_conversation(&older).unwrap();
    save_conversation(&newer).unwrap();
    let list = list_conversations();
    assert_eq!(list.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), vec!["200", "100"]);
    let loaded = load_conversation("200").unwrap();
    assert!(!loaded.messages[0].to_string().contains("base64"), "image data not saved");
    assert!(loaded.messages[0]["content"].as_str().unwrap().contains("[ảnh đã gửi trước đó]"));
    assert_eq!(loaded.entries, newer.entries);
    assert!(load_conversation("../meta-cache").is_none());
    assert!(save_conversation(&Conversation { id: "a/b".into(), ..Default::default() }).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}
