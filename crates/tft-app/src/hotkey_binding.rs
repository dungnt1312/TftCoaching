//! Rebindable global hotkeys, the pure part: what a binding is (modifiers + one key), its text form
//! ("Ctrl+Shift+F5", used in the prefs file and in the UI), validation, and the Win32 numbers
//! `global_hotkey.rs` registers. No UI, no OS calls.

use serde::{Deserialize, Serialize};

/// What a global hotkey does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyAction {
    /// Show / hide the app (during a match: over the game).
    ToggleApp,
    /// Show / hide the pinned comp strip.
    TogglePinned,
}

impl HotkeyAction {
    pub const ALL: [HotkeyAction; 2] = [HotkeyAction::ToggleApp, HotkeyAction::TogglePinned];

    /// Position in `ALL` and in every `[_; 2]` indexed by action.
    pub fn index(self) -> usize {
        self as usize
    }

    pub fn default_binding(self) -> HotkeyBinding {
        let key = match self {
            HotkeyAction::ToggleApp => 'Q',
            HotkeyAction::TogglePinned => 'W',
        };
        HotkeyBinding { ctrl: false, alt: true, shift: false, win: false, key: HotkeyKey::Char(key) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyKey {
    /// 'A'..='Z' or '0'..='9'.
    Char(char),
    /// F1..=F12.
    F(u8),
}

impl HotkeyKey {
    /// "q", "Q", "7", "f5", "F12" (GPUI key names and the text form alike).
    fn parse(text: &str) -> Option<HotkeyKey> {
        let upper = text.trim().to_ascii_uppercase();
        let mut chars = upper.chars();
        match (chars.next(), chars.as_str()) {
            (Some(c), "") if c.is_ascii_uppercase() || c.is_ascii_digit() => Some(HotkeyKey::Char(c)),
            (Some('F'), digits) => digits.parse().ok().filter(|n| (1..=12).contains(n) && !digits.starts_with('0')).map(HotkeyKey::F),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyError {
    /// A bare key would swallow normal typing system-wide.
    NoModifier,
    UnsupportedKey,
    /// Same combination as the other action.
    Duplicate,
}

/// Modifier set (at least one) + one key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HotkeyBinding {
    ctrl: bool,
    alt: bool,
    shift: bool,
    win: bool,
    key: HotkeyKey,
}

impl HotkeyBinding {
    /// From a pressed combination; `key` is the key's name ("q", "f5").
    pub fn new(ctrl: bool, alt: bool, shift: bool, win: bool, key: &str) -> Result<HotkeyBinding, HotkeyError> {
        let key = HotkeyKey::parse(key).ok_or(HotkeyError::UnsupportedKey)?;
        if !(ctrl || alt || shift || win) {
            return Err(HotkeyError::NoModifier);
        }
        Ok(HotkeyBinding { ctrl, alt, shift, win, key })
    }

    /// Reads the text form; modifiers in any order and case ("alt+q", "Shift + Ctrl + F5").
    pub fn parse(text: &str) -> Result<HotkeyBinding, HotkeyError> {
        let mut parts: Vec<&str> = text.split('+').map(str::trim).collect();
        let key = parts.pop().unwrap_or_default();
        let (mut ctrl, mut alt, mut shift, mut win) = (false, false, false, false);
        for part in parts {
            match part.to_ascii_lowercase().as_str() {
                "ctrl" => ctrl = true,
                "alt" => alt = true,
                "shift" => shift = true,
                "win" => win = true,
                _ => return Err(HotkeyError::UnsupportedKey),
            }
        }
        HotkeyBinding::new(ctrl, alt, shift, win, key)
    }

    /// `fsModifiers` of `RegisterHotKey` (MOD_ALT 1, MOD_CONTROL 2, MOD_SHIFT 4, MOD_WIN 8).
    pub fn win32_modifiers(&self) -> u32 {
        u32::from(self.alt) | u32::from(self.ctrl) << 1 | u32::from(self.shift) << 2 | u32::from(self.win) << 3
    }

    /// Virtual-key code: letters and digits are their ASCII code, F1 is 0x70.
    pub fn win32_vk(&self) -> u32 {
        match self.key {
            HotkeyKey::Char(c) => c as u32,
            HotkeyKey::F(n) => 0x6F + u32::from(n),
        }
    }
}

/// The text form, e.g. "Ctrl+Alt+Q".
impl std::fmt::Display for HotkeyBinding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (on, name) in [(self.ctrl, "Ctrl"), (self.alt, "Alt"), (self.shift, "Shift"), (self.win, "Win")] {
            if on {
                write!(f, "{name}+")?;
            }
        }
        match self.key {
            HotkeyKey::Char(c) => write!(f, "{c}"),
            HotkeyKey::F(n) => write!(f, "F{n}"),
        }
    }
}

/// Both bindings as kept in `ui-prefs.json`: the text form, "" = turned off. Text that does not
/// parse (hand-edited file) falls back to the default instead of failing the whole prefs file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HotkeyPrefs {
    toggle_app: String,
    toggle_pinned: String,
}

impl Default for HotkeyPrefs {
    fn default() -> Self {
        Self { toggle_app: HotkeyAction::ToggleApp.default_binding().to_string(), toggle_pinned: HotkeyAction::TogglePinned.default_binding().to_string() }
    }
}

impl HotkeyPrefs {
    /// `None` = turned off.
    pub fn get(&self, action: HotkeyAction) -> Option<HotkeyBinding> {
        let text = match action {
            HotkeyAction::ToggleApp => &self.toggle_app,
            HotkeyAction::TogglePinned => &self.toggle_pinned,
        };
        if text.trim().is_empty() {
            return None;
        }
        Some(HotkeyBinding::parse(text).unwrap_or_else(|_| action.default_binding()))
    }

    /// Indexed by `HotkeyAction::index`.
    pub fn bindings(&self) -> [Option<HotkeyBinding>; 2] {
        HotkeyAction::ALL.map(|action| self.get(action))
    }

    /// Changes one binding (`None` turns it off); refuses the other action's combination.
    pub fn set(&mut self, action: HotkeyAction, binding: Option<HotkeyBinding>) -> Result<(), HotkeyError> {
        let taken = HotkeyAction::ALL.into_iter().any(|other| other != action && binding.is_some() && self.get(other) == binding);
        if taken {
            return Err(HotkeyError::Duplicate);
        }
        let text = binding.map(|b| b.to_string()).unwrap_or_default();
        match action {
            HotkeyAction::ToggleApp => self.toggle_app = text,
            HotkeyAction::TogglePinned => self.toggle_pinned = text,
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_form_round_trips() {
        for text in ["Alt+Q", "Ctrl+Shift+F5", "Ctrl+Alt+Shift+Win+0", "Win+F12", "Shift+Z"] {
            assert_eq!(HotkeyBinding::parse(text).unwrap().to_string(), text);
        }
        // Order, case and spaces are normalised.
        assert_eq!(HotkeyBinding::parse(" shift + CTRL + f5 ").unwrap().to_string(), "Ctrl+Shift+F5");
    }

    #[test]
    fn rejects_no_modifier_and_unsupported_keys() {
        assert_eq!(HotkeyBinding::parse("Q"), Err(HotkeyError::NoModifier));
        assert_eq!(HotkeyBinding::new(false, false, false, false, "f1"), Err(HotkeyError::NoModifier));
        for text in ["", "Alt+", "Alt+F13", "Alt+F0", "Alt+F01", "Alt+Space", "Alt+!", "Hyper+Q", "Alt+QQ", "Alt+é"] {
            assert_eq!(HotkeyBinding::parse(text), Err(HotkeyError::UnsupportedKey), "{text:?}");
        }
    }

    #[test]
    fn win32_numbers() {
        let alt_q = HotkeyBinding::parse("Alt+Q").unwrap();
        assert_eq!((alt_q.win32_modifiers(), alt_q.win32_vk()), (1, 0x51));
        let all = HotkeyBinding::parse("Ctrl+Alt+Shift+Win+F12").unwrap();
        assert_eq!((all.win32_modifiers(), all.win32_vk()), (15, 0x7B));
        assert_eq!(HotkeyBinding::parse("Ctrl+7").unwrap().win32_vk(), 0x37);
    }

    #[test]
    fn prefs_default_disable_and_reject_duplicate() {
        let mut prefs = HotkeyPrefs::default();
        assert_eq!(prefs.bindings().map(|b| b.unwrap().to_string()), ["Alt+Q", "Alt+W"]);
        // The other action's combination is refused, the action's own one is not.
        let alt_w = HotkeyBinding::parse("Alt+W").unwrap();
        assert_eq!(prefs.set(HotkeyAction::ToggleApp, Some(alt_w)), Err(HotkeyError::Duplicate));
        assert_eq!(prefs.set(HotkeyAction::TogglePinned, Some(alt_w)), Ok(()));
        // Both may be off at once.
        prefs.set(HotkeyAction::ToggleApp, None).unwrap();
        prefs.set(HotkeyAction::TogglePinned, None).unwrap();
        assert_eq!(prefs.bindings(), [None, None]);
        prefs.set(HotkeyAction::ToggleApp, Some(alt_w)).unwrap();
        assert_eq!(prefs.get(HotkeyAction::ToggleApp), Some(alt_w));
    }

    #[test]
    fn prefs_json_old_files_and_bad_text() {
        // A file written before the setting existed.
        assert_eq!(serde_json::from_str::<HotkeyPrefs>("{}").unwrap(), HotkeyPrefs::default());
        let prefs: HotkeyPrefs = serde_json::from_str(r#"{"toggle_app":"","toggle_pinned":"nonsense"}"#).unwrap();
        assert_eq!(prefs.get(HotkeyAction::ToggleApp), None);
        assert_eq!(prefs.get(HotkeyAction::TogglePinned), Some(HotkeyAction::TogglePinned.default_binding()));
        let mut changed = HotkeyPrefs::default();
        changed.set(HotkeyAction::TogglePinned, Some(HotkeyBinding::parse("Ctrl+Shift+F5").unwrap())).unwrap();
        let json = serde_json::to_string(&changed).unwrap();
        assert_eq!(serde_json::from_str::<HotkeyPrefs>(&json).unwrap(), changed);
    }
}
