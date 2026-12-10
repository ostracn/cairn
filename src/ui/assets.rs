use gpui_kit::assets::{Assets, icon_assets};
use gpui_kit::*;
use std::borrow::Cow;

// The kit only embeds a small default icon set; the sidebar's places need these extras.
icon_assets!(
    PlaceIcons,
    [
        House,
        Monitor,
        Download,
        Image,
        Music,
        Video,
        FileArchive,
        FileCode,
        AppWindow
    ]
);

/// A solid folder; the kit only has outline folders.
pub const FOLDER_FILLED: &str = "icons/folder-filled.svg";

/// The kit's default icons plus the place icons.
pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == FOLDER_FILLED {
            return Ok(Some(Cow::Borrowed(include_bytes!("folder-filled.svg"))));
        }
        match PlaceIcons.load(path)? {
            Some(bytes) => Ok(Some(bytes)),
            None => Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = Assets.list(path)?;
        paths.extend(PlaceIcons.list(path)?);
        if FOLDER_FILLED.starts_with(path) {
            paths.push(FOLDER_FILLED.into());
        }
        paths.sort();
        paths.dedup();
        Ok(paths)
    }
}

#[cfg(test)]
mod tests {
    use super::{AppAssets, AssetSource as _};
    use crate::ui::app::place_icon_names;
    use gpui_kit::assets::IconName;

    // An icon missing from the bundle draws nothing, so every icon the UI uses must load.
    #[test]
    fn every_icon_cairn_uses_is_bundled() {
        let mut used = vec![
            IconName::Folder,
            IconName::File,
            IconName::ArrowLeft,
            IconName::ArrowRight,
            IconName::ArrowUp,
            IconName::RefreshCw,
            IconName::Plus,
            IconName::Close,
            IconName::HardDrive,
            IconName::ChevronUp,
            IconName::ChevronDown,
            IconName::FileText,
        ];
        used.extend(crate::ui::rows::kind_icons());
        assert!(AppAssets.load(super::FOLDER_FILLED).unwrap().is_some());
        used.extend(place_icon_names());
        for icon in used {
            let path = icon.path();
            assert!(
                AppAssets.load(&path).unwrap().is_some(),
                "{path} is not bundled"
            );
        }
    }
}
