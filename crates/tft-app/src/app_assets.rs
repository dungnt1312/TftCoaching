//! Assets of the port, embedded in the binary: Lens UI Kit icons (`icons/lens/*.svg`, from
//! `scripts/export-lens-icons.mjs`), the legacy icon set redrawn on the Lens 1.75 stroke
//! (`icons/app/*.svg`, from `scripts/export-legacy-icons.mjs`), TFT game art for the sidebar and the
//! logo (`icons/tft/*.png`). Anything else falls
//! back to gpui-kit's bundled assets (used internally by gpui-component widgets).

use gpui_kit::component::IconNamed;
use gpui_kit::*;
use std::borrow::Cow;

#[derive(rust_embed::RustEmbed)]
#[folder = "assets"]
#[include = "icons/app/*.svg"]
#[include = "icons/lens/*.svg"]
#[include = "icons/tft/*.png"]
struct EmbeddedAssets;

pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(file) = EmbeddedAssets::get(path) {
            return Ok(Some(file.data));
        }
        gpui_kit::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut items = gpui_kit::assets::Assets.list(path)?;
        items.extend(EmbeddedAssets::iter().filter(|p| p.starts_with(path)).map(|p| SharedString::from(p.to_string())));
        Ok(items)
    }
}

/// An icon by its legacy kebab-case name (`UsersIcon` → `"users"`, `ChevronIcon pointing=down` →
/// `"chevron-down"`). The Lens kit's own glyph is used when it has one for the same meaning;
/// otherwise the legacy glyph (same 24px grid and 1.75 stroke) fills the gap, as the kit prescribes.
#[derive(Clone, Copy)]
pub struct AppIcon(pub &'static str);

/// Legacy icon name → Lens icon name, for glyphs the kit draws itself.
fn lens_equivalent(legacy: &str) -> Option<&'static str> {
    Some(match legacy {
        "home" => "home",
        "search" => "search",
        "more" => "more",
        "x" | "close" => "close",
        "plus" => "plus",
        "user" => "user",
        "image" => "image",
        "mic" => "mic",
        "link" => "link",
        "trash" => "trash",
        "eye" => "eye",
        "send" => "send",
        "play" => "play",
        "star" => "star",
        "bookmark" => "bookmark",
        "chevron-down" => "chevron-down",
        "arrow-left" => "back",
        "arrow-right" => "forward",
        _ => return None,
    })
}

impl IconNamed for AppIcon {
    fn path(self) -> SharedString {
        match lens_equivalent(self.0) {
            Some(lens) => format!("icons/lens/{lens}.svg").into(),
            None => format!("icons/app/{}.svg", self.0).into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::EmbeddedAssets;

    #[test]
    fn embeds_icons() {
        assert!(EmbeddedAssets::get("icons/app/window-close.svg").is_some());
        assert!(EmbeddedAssets::get("icons/app/refresh.svg").is_some());
        assert!(EmbeddedAssets::get("icons/lens/search.svg").is_some());
        assert!(EmbeddedAssets::get("icons/tft/logo.png").is_some());
        assert!(EmbeddedAssets::get("icons/tft/comps.png").is_some());
    }
}
