use std::path::PathBuf;
use windows::Win32::Storage::FileSystem::GetLogicalDrives;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music, FOLDERID_Pictures,
    FOLDERID_Profile, FOLDERID_Videos, KF_FLAG_DEFAULT, SHGetKnownFolderPath,
};
use windows::core::GUID;

pub struct Place {
    pub name: String,
    pub path: PathBuf,
}

/// One entry per drive letter Windows reports, like "C:\".
pub fn drives() -> Vec<Place> {
    // SAFETY: takes no arguments and only returns a bit mask of drive letters.
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|bit| mask & (1 << bit) != 0)
        .map(|bit| {
            let root = format!("{}:\\", (b'A' + bit) as char);
            Place {
                name: root.clone(),
                path: PathBuf::from(root),
            }
        })
        .collect()
}

/// Desktop, Documents, Downloads, Pictures, Music, Videos and Home, skipping any Windows cannot find.
pub fn known_folders() -> Vec<Place> {
    let folders: [(&str, GUID); 7] = [
        ("Home", FOLDERID_Profile),
        ("Desktop", FOLDERID_Desktop),
        ("Documents", FOLDERID_Documents),
        ("Downloads", FOLDERID_Downloads),
        ("Pictures", FOLDERID_Pictures),
        ("Music", FOLDERID_Music),
        ("Videos", FOLDERID_Videos),
    ];
    folders
        .into_iter()
        .filter_map(|(name, id)| {
            Some(Place {
                name: name.to_string(),
                path: known_folder(&id)?,
            })
        })
        .collect()
}

fn known_folder(id: &GUID) -> Option<PathBuf> {
    // SAFETY: `id` points to a valid GUID for the whole call; no token means the current user.
    let wide = unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None) }.ok()?;
    // SAFETY: `wide` is a valid null-terminated string that Windows allocated for us.
    let path = unsafe { wide.to_string() }.ok();
    // SAFETY: Windows documents that this string must be freed with CoTaskMemFree, once.
    unsafe { CoTaskMemFree(Some(wide.0 as *const _)) };
    path.map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_drive_is_listed() {
        assert!(drives().iter().any(|d| d.path.join("Windows").exists()));
    }

    #[test]
    fn home_and_desktop_exist() {
        let found = known_folders();
        for name in ["Home", "Desktop"] {
            let place = found.iter().find(|p| p.name == name).expect(name);
            assert!(place.path.is_dir());
        }
    }
}
