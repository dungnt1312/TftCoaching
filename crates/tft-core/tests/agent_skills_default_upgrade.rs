//! A default skill the app rewrote ("phan-tich-tran" after v0.2.3) replaces its old text in an
//! existing install, but only when nobody edited that text.

use tft_core::agent_skills_store::{delete_skill, list_skills, read_skill};

const OLD: &str = include_str!("fixtures/skill_phan_tich_tran_v0_2_3.md");

#[test]
fn untouched_old_default_is_replaced_edited_one_is_kept() {
    let dir = std::env::temp_dir().join(format!("tft-skills-upgrade-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let skills = dir.join("agent-skills");
    std::fs::create_dir_all(&skills).unwrap();
    let file = skills.join("phan-tich-tran.md");
    let store = |content: &str| std::fs::write(&file, format!("---\nname: phan-tich-tran\ndescription: cũ\n---\n{content}\n")).unwrap();
    std::fs::write(skills.join(".seeded"), "phan-tich-tran").unwrap();
    // SAFETY: single test in this binary; nothing else reads the env concurrently.
    unsafe { std::env::set_var("TFT_CACHE_DIR", &dir) };

    // Windows line ends (how some builds stored it) count as the same text.
    for old in [OLD.replace("\r\n", "\n"), OLD.replace("\r\n", "\n").replace('\n', "\r\n")] {
        store(old.trim());
        let new = read_skill("phan-tich-tran").unwrap();
        assert!(!new.content.contains("3 lỗi lớn nhất") && new.content.contains("get_match_detail"));
        assert!(new.description != "cũ" && new.content.chars().count() <= 6000);
    }

    store(&format!("{}\nDòng anh thêm.", OLD.trim()));
    let edited = read_skill("phan-tich-tran").unwrap();
    assert!(edited.content.contains("Dòng anh thêm.") && edited.description == "cũ");

    delete_skill("phan-tich-tran");
    assert!(!list_skills().iter().any(|s| s.name == "phan-tich-tran"));
    let _ = std::fs::remove_dir_all(&dir);
}
