//! Accent-insensitive Vietnamese search: "vo cuc" finds "Vô Cực Kiếm", "dau truong" finds
//! "Đấu Trường". Build a `SearchKey` once per row (cache it), then `matches(query)` per keystroke.
//! A query matches when every word of it appears in the key (any order).

/// Base letter of a Vietnamese/Latin accented character (lowercase).
fn fold_char(c: char) -> char {
    const GROUPS: [(&str, char); 7] = [
        ("àáạảãâầấậẩẫăằắặẳẵ", 'a'),
        ("èéẹẻẽêềếệểễ", 'e'),
        ("ìíịỉĩ", 'i'),
        ("òóọỏõôồốộổỗơờớợởỡ", 'o'),
        ("ùúụủũưừứựửữ", 'u'),
        ("ỳýỵỷỹ", 'y'),
        ("đ", 'd'),
    ];
    for (letters, base) in GROUPS {
        if letters.contains(c) {
            return base;
        }
    }
    c
}

/// Lowercased, accent-free, punctuation → space, single-spaced.
pub fn normalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last_space = true;
    for c in text.chars().flat_map(char::to_lowercase).map(fold_char) {
        if c.is_alphanumeric() {
            out.push(c);
            last_space = false;
        } else if !last_space {
            out.push(' ');
            last_space = true;
        }
    }
    out.trim_end().to_string()
}

/// Pre-normalized text of one searchable row (name + aliases joined).
#[derive(Debug, Clone, Default)]
pub struct SearchKey(String);

impl SearchKey {
    pub fn new<'a>(parts: impl IntoIterator<Item = &'a str>) -> Self {
        SearchKey(parts.into_iter().map(normalize).collect::<Vec<_>>().join(" | "))
    }

    /// `query` must already be normalized (`normalize`). Empty query matches everything.
    pub fn matches(&self, query: &str) -> bool {
        query.split(' ').filter(|w| !w.is_empty()).all(|w| self.0.contains(w))
    }

    /// Like `matches`, but every query word must start a word of the key ("ma" finds Malzahar or
    /// Mariachi, not names with "ma" in the middle): what the Comps list filter uses.
    pub fn matches_word_starts(&self, query: &str) -> bool {
        query.split(' ').filter(|w| !w.is_empty()).all(|q| self.0.split([' ', '|']).any(|w| w.starts_with(q)))
    }

    /// Higher = better: exact word start beats substring; used to rank palette results.
    pub fn score(&self, query: &str) -> u32 {
        if query.is_empty() || !self.matches(query) {
            return 0;
        }
        let starts = self.0.starts_with(query) as u32 * 4;
        let word_start = self.0.split([' ', '|']).any(|w| w.starts_with(query)) as u32 * 2;
        1 + starts + word_start
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_vietnamese_and_matches_words() {
        assert_eq!(normalize("Vô Cực Kiếm"), "vo cuc kiem");
        assert_eq!(normalize("  Đấu-Trường  Chân Lý! "), "dau truong chan ly");
        let key = SearchKey::new(["Vô Cực Kiếm", "Kiếm B.F."]);
        assert!(key.matches(&normalize("vo cuc")));
        assert!(key.matches(&normalize("kiem vo")));
        assert!(key.matches(&normalize("VÔ CỰC")));
        assert!(!key.matches(&normalize("cung xanh")));
        assert!(key.matches(""));
        assert!(SearchKey::new(["Jhin"]).score("jh") > SearchKey::new(["Cổ Điển Jhin"]).score("jh"));
    }

    #[test]
    fn word_start_matching_ignores_mid_word_hits() {
        let key = SearchKey::new(["Ashe Dũng Sĩ", "Garen", "Nước Mắt Nữ Thần"]);
        assert!(key.matches_word_starts("ash"));
        assert!(key.matches_word_starts("dung si"));
        assert!(key.matches_word_starts("mat"));
        assert!(!key.matches_word_starts("she"));
        assert!(!key.matches_word_starts("ren"));
        assert!(key.matches_word_starts(""));
    }
}
