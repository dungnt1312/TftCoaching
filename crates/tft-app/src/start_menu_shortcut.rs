//! "TftCoaching" in the Start menu, so Windows Search finds the app: it ships as a bare portable
//! exe with no installer to create a shortcut. Created on the first start, and again only when the
//! exe runs from another path (moved, or a newer portable file downloaded by hand), so a shortcut
//! the user deleted stays deleted. Cài đặt > Dữ liệu switches it on / off.

use crate::app_root::AppRoot;
use gpui_kit::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const FILE_NAME: &str = "TftCoaching.lnk";

/// Remembered in `ui-prefs.json`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StartMenuPrefs {
    /// Switched off in the settings.
    pub off: bool,
    /// Exe the shortcut was last created for.
    pub created_for: Option<PathBuf>,
}

impl StartMenuPrefs {
    /// Whether this start should write the shortcut.
    fn needs_create(&self, exe: &Path) -> bool {
        !self.off && self.created_for.as_deref() != Some(exe)
    }
}

/// True when the shortcut file is there (what the settings checkbox shows).
pub fn exists() -> bool {
    shortcut_path().is_ok_and(|p| p.is_file())
}

/// Creates (pointing at the running exe) or deletes the shortcut. Blocking COM / disk work:
/// call it off the UI thread.
fn apply(on: bool) -> anyhow::Result<PathBuf> {
    let exe = std::env::current_exe()?;
    let link = shortcut_path()?;
    if on {
        write_shortcut(&link, &exe)?;
    } else if link.exists() {
        std::fs::remove_file(&link)?;
    }
    Ok(exe)
}

impl AppRoot {
    /// Called once at start-up. Dev builds and runs with their own data folder (tests, off-screen
    /// captures) must not leave a shortcut to themselves.
    pub(crate) fn ensure_start_menu_shortcut(&mut self, cx: &mut Context<Self>) {
        if cfg!(debug_assertions) || std::env::var_os("TFT_CACHE_DIR").is_some() {
            return;
        }
        if std::env::current_exe().is_ok_and(|exe| self.prefs.start_menu.needs_create(&exe)) {
            self.set_start_menu_shortcut(true, cx);
        }
    }

    /// Applies the choice in the background, then remembers it and tells the settings window.
    pub(crate) fn set_start_menu_shortcut(&mut self, on: bool, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let result = cx.background_spawn(async move { apply(on) }).await;
            let _ = this.update(cx, |root, cx| {
                let error = match result {
                    Ok(exe) => {
                        root.prefs.start_menu = StartMenuPrefs { off: !on, created_for: on.then_some(exe) };
                        root.save_prefs();
                        None
                    }
                    Err(err) => {
                        let what = if on { "tạo" } else { "xoá" };
                        Some(SharedString::from(format!("Không {what} được lối tắt: {err:#}")))
                    }
                };
                root.settings.update(cx, |view, cx| view.set_start_menu_state(exists(), error, cx));
            });
        })
        .detach();
    }
}

#[cfg(windows)]
fn shortcut_path() -> anyhow::Result<PathBuf> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{FOLDERID_Programs, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
    // SAFETY: the returned buffer is copied, then freed as the API asks.
    unsafe {
        let raw = SHGetKnownFolderPath(&FOLDERID_Programs, KF_FLAG_DEFAULT, None)?;
        let dir = raw.to_string();
        CoTaskMemFree(Some(raw.as_ptr() as *const _));
        Ok(PathBuf::from(dir?).join(FILE_NAME))
    }
}

/// Writes (or overwrites) a `.lnk` at `link` that starts `exe` with the exe's own icon.
#[cfg(windows)]
fn write_shortcut(link: &Path, exe: &Path) -> anyhow::Result<()> {
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile};
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    use windows::core::{HSTRING, Interface as _};

    /// Balances a successful `CoInitializeEx`, after the COM objects below are released.
    struct ComGuard(bool);
    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.0 {
                unsafe { CoUninitialize() };
            }
        }
    }

    // SAFETY: plain COM calls with owned strings that outlive them. A failed init only means the
    // thread already uses another COM mode, which works too.
    unsafe {
        let _com = ComGuard(CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok());
        let shell_link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let exe_text = HSTRING::from(exe.as_os_str());
        shell_link.SetPath(&exe_text)?;
        shell_link.SetIconLocation(&exe_text, 0)?;
        if let Some(dir) = exe.parent() {
            shell_link.SetWorkingDirectory(&HSTRING::from(dir.as_os_str()))?;
        }
        shell_link.cast::<IPersistFile>()?.Save(&HSTRING::from(link.as_os_str()), true)?;
    }
    Ok(())
}

#[cfg(not(windows))]
fn shortcut_path() -> anyhow::Result<PathBuf> {
    anyhow::bail!("chỉ có trên Windows")
}

#[cfg(not(windows))]
fn write_shortcut(_link: &Path, _exe: &Path) -> anyhow::Result<()> {
    anyhow::bail!("chỉ có trên Windows")
}

#[cfg(test)]
mod tests {
    // Not `super::*`: that would bring in gpui's own `test` attribute.
    use super::{FILE_NAME, StartMenuPrefs, write_shortcut};
    use std::path::Path;

    #[test]
    fn created_once_per_exe_path_unless_switched_off() {
        let exe = Path::new(r"C:\Apps\TftCoaching.exe");
        let mut prefs = StartMenuPrefs::default();
        assert!(prefs.needs_create(exe), "first start");
        prefs.created_for = Some(exe.to_path_buf());
        assert!(!prefs.needs_create(exe), "a shortcut the user deleted is not brought back");
        assert!(prefs.needs_create(Path::new(r"D:\TftCoaching.exe")), "moved exe");
        prefs = StartMenuPrefs { off: true, created_for: None };
        assert!(!prefs.needs_create(exe));
    }

    #[cfg(windows)]
    #[test]
    fn writes_and_overwrites_a_link_to_the_exe() {
        let dir = std::env::temp_dir().join(format!("tft-start-menu-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let link = dir.join(FILE_NAME);
        for name in ["Cũ.exe", "Tướng mới.exe"] {
            let exe = dir.join(name);
            std::fs::write(&exe, b"x").unwrap();
            write_shortcut(&link, &exe).unwrap();
            // The target is stored as UTF-16 inside the .lnk.
            let wanted: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
            let bytes = std::fs::read(&link).unwrap();
            assert!(bytes.windows(wanted.len()).any(|w| w == wanted), "{name}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
