//! Rewritten default skills reach installs that already have the old text: a skill file is replaced
//! only while its content is exactly one the app shipped before. A skill the user (or the AI)
//! edited is kept, a deleted one stays deleted.

use sha2::{Digest, Sha256};

/// (skill name, SHA-256 of a retired default content; LF line ends, trimmed).
const RETIRED_CONTENTS: [(&str, &str); 1] = [
    // Up to v0.2.3: every answer had to list "3 lỗi lớn nhất".
    ("phan-tich-tran", "06801bf026dbca20542dca4d7bc3bd184a7cbbcdcaaa268d907b28c0c0198990"),
];

/// True when `content` (as parsed from the skill file) is an old default nobody edited.
pub(crate) fn is_retired_default(name: &str, content: &str) -> bool {
    let mut retired = RETIRED_CONTENTS.iter().filter(|(n, _)| *n == name).peekable();
    if retired.peek().is_none() {
        return false;
    }
    let hash: String = Sha256::digest(content.trim().as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
    retired.any(|(_, old)| *old == hash)
}
