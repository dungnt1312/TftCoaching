//! Defaults added after an install's first run ("phan-tich-tran") are seeded once into the
//! existing skills folder, and stay deleted when the user removes them.

use tft_core::agent_skills_store::{delete_skill, list_skills, read_skill};

#[test]
fn new_default_seeded_once_into_existing_install() {
    let dir = std::env::temp_dir().join(format!("tft-skills-seed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // An install from before the marker: only the original defaults, no ".seeded" file.
    std::fs::create_dir_all(dir.join("agent-skills")).unwrap();
    std::fs::write(dir.join("agent-skills").join("chon-loi.md"), "---\nname: chon-loi\ndescription: x\n---\nbody\n").unwrap();
    // SAFETY: single test in this binary; nothing else reads the env concurrently.
    unsafe { std::env::set_var("TFT_CACHE_DIR", &dir) };

    let names: Vec<String> = list_skills().into_iter().map(|s| s.name).collect();
    assert!(names.contains(&"phan-tich-tran".to_string()), "{names:?}");
    let guide = read_skill("huong-dan-doi-hinh").unwrap();
    assert!(guide.content.contains("get_comp_details") && guide.content.contains("lookup_game_entities") && guide.content.contains("get_player_history"));
    assert!(guide.content.chars().count() <= 6000);
    // Originals the user had deleted before are not brought back.
    assert!(!names.contains(&"do-khoi-dau".to_string()), "{names:?}");
    let skill = read_skill("phan-tich-tran").unwrap();
    assert!(skill.content.contains("get_match_detail") && !skill.description.is_empty());

    // Deleted by the user → not re-seeded.
    delete_skill("phan-tich-tran");
    assert!(read_skill("phan-tich-tran").is_none());
    assert!(!list_skills().iter().any(|s| s.name == "phan-tich-tran"));
    let _ = std::fs::remove_dir_all(&dir);
}
