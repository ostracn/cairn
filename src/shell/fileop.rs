use std::cell::Cell;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{E_ABORT, E_INVALIDARG, ERROR_ALREADY_EXISTS};
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_DIRECTORY;
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::UI::Shell::{
    FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_RENAMEONCOLLISION, FOF_SILENT,
    FileOperation, IFileOperation, IShellItem, SHCreateItemFromParsingName,
};
use windows::core::{Error, PCWSTR, Result};

/// Whether Windows may show its own progress and conflict windows. Tests use Hide.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ui {
    Show,
    Hide,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Delete {
    RecycleBin,
    Permanent,
}

/// What it takes to reverse the last operation. Deletes are not here: the Recycle Bin restores those.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Undo {
    Rename { from: PathBuf, to: PathBuf },
    Copy { created: Vec<PathBuf> },
    Move { moved: Vec<(PathBuf, PathBuf)> },
}

thread_local! {
    static COM_READY: Cell<bool> = const { Cell::new(false) };
}

// The UI thread is already set up by gpui; test threads are not. Asking twice is harmless.
pub(super) fn init_com() {
    if !COM_READY.get() {
        // SAFETY: plain call with no pointers; a result of "already initialised" is fine.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        COM_READY.set(true);
    }
}

fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(Some(0)).collect()
}

fn item(path: &Path) -> Result<IShellItem> {
    init_com();
    let path = wide(path.as_os_str());
    // SAFETY: `path` ends in a zero and outlives the call.
    unsafe { SHCreateItemFromParsingName(PCWSTR(path.as_ptr()), None) }
}

/// Queue work on one IFileOperation and run it.
fn run(ui: Ui, queue: impl FnOnce(&IFileOperation) -> Result<()>, recycle: bool) -> Result<()> {
    init_com();
    // SAFETY: creates a COM object; the returned interface releases itself on Drop.
    let op: IFileOperation = unsafe { CoCreateInstance(&FileOperation, None, CLSCTX_ALL)? };
    // Errors are reported by cairn itself, so Windows' own error window stays off.
    let mut flags = FOF_NOERRORUI;
    if recycle {
        flags |= FOF_ALLOWUNDO;
    }
    if ui == Ui::Hide {
        // Hidden runs must never wait for a click: no prompts, and a name clash gets a new name, not an overwrite.
        flags |= FOF_SILENT | FOF_NOCONFIRMATION | FOF_RENAMEONCOLLISION;
    }
    // SAFETY: `op` is a live COM object and the calls below only pass live shell items.
    unsafe {
        op.SetOperationFlags(flags)?;
        queue(&op)?;
        op.PerformOperations()?;
        // With error windows off, a failed item and a Cancel click both end up here.
        if op.GetAnyOperationsAborted()?.as_bool() {
            return Err(Error::new(
                E_ABORT,
                "Not everything was done: it was cancelled, in use, or access was denied.",
            ));
        }
        Ok(())
    }
}

fn check_name(name: &str) -> Result<()> {
    crate::model::names::validate(name).map_err(|_| Error::from(E_INVALIDARG))
}

pub fn new_folder(parent: &Path, name: &str, ui: Ui) -> Result<()> {
    check_name(name)?;
    let parent_item = item(parent)?;
    let name = wide(OsStr::new(name));
    // SAFETY: `name` ends in a zero and outlives the call.
    run(
        ui,
        |op| unsafe {
            op.NewItem(
                &parent_item,
                FILE_ATTRIBUTE_DIRECTORY.0,
                PCWSTR(name.as_ptr()),
                PCWSTR::null(),
                None,
            )
        },
        false,
    )
}

/// Callers validate user-typed names; undo passes names read from disk, which must always work.
pub fn rename(path: &Path, new_name: &str, ui: Ui) -> Result<Undo> {
    if path.with_file_name(new_name).exists() {
        return Err(Error::from(ERROR_ALREADY_EXISTS.to_hresult()));
    }
    let source = item(path)?;
    let name = wide(OsStr::new(new_name));
    // SAFETY: `name` ends in a zero and outlives the call.
    run(
        ui,
        |op| unsafe { op.RenameItem(&source, PCWSTR(name.as_ptr()), None) },
        false,
    )?;
    let to = path.with_file_name(new_name);
    Ok(Undo::Rename {
        from: path.to_path_buf(),
        to,
    })
}

/// Copy items into a folder. The result lists only copies that are new, so undo never touches
/// a file that was already there.
pub fn copy(items: &[PathBuf], dest: &Path, ui: Ui) -> Result<Option<Undo>> {
    let fresh = free_targets(items, dest);
    let dest_item = item(dest)?;
    transfer(ui, items, &dest_item, false)?;
    let created: Vec<PathBuf> = fresh
        .into_iter()
        .map(|(_, to)| to)
        .filter(|to| to.exists())
        .collect();
    Ok((!created.is_empty()).then_some(Undo::Copy { created }))
}

pub fn move_to(items: &[PathBuf], dest: &Path, ui: Ui) -> Result<Option<Undo>> {
    let fresh = free_targets(items, dest);
    let dest_item = item(dest)?;
    transfer(ui, items, &dest_item, true)?;
    let moved: Vec<(PathBuf, PathBuf)> = fresh
        .into_iter()
        .filter(|(from, to)| to.exists() && !from.exists())
        .collect();
    Ok((!moved.is_empty()).then_some(Undo::Move { moved }))
}

pub fn delete(items: &[PathBuf], how: Delete, ui: Ui) -> Result<()> {
    let shell_items = items.iter().map(|p| item(p)).collect::<Result<Vec<_>>>()?;
    // SAFETY: every item is a live shell item.
    run(
        ui,
        |op| {
            shell_items
                .iter()
                .try_for_each(|i| unsafe { op.DeleteItem(i, None) })
        },
        how == Delete::RecycleBin,
    )
}

pub fn undo(record: &Undo, delete_copies: Delete, ui: Ui) -> Result<()> {
    match record {
        Undo::Rename { from, to } => {
            let old_name = from.file_name().ok_or_else(|| Error::from(E_INVALIDARG))?;
            rename(to, &old_name.to_string_lossy(), ui).map(drop)
        }
        Undo::Copy { created } => delete(created, delete_copies, ui),
        Undo::Move { moved } => {
            for (original, now) in moved {
                let folder = original.parent().ok_or_else(|| Error::from(E_INVALIDARG))?;
                transfer(ui, std::slice::from_ref(now), &item(folder)?, true)?;
            }
            Ok(())
        }
    }
}

fn transfer(ui: Ui, items: &[PathBuf], dest: &IShellItem, is_move: bool) -> Result<()> {
    let sources = items.iter().map(|p| item(p)).collect::<Result<Vec<_>>>()?;
    // SAFETY: every item is a live shell item; a null new name keeps the old one.
    run(
        ui,
        |op| {
            sources.iter().try_for_each(|s| unsafe {
                if is_move {
                    op.MoveItem(s, dest, PCWSTR::null(), None)
                } else {
                    op.CopyItem(s, dest, PCWSTR::null(), None)
                }
            })
        },
        false,
    )
}

/// (item, where it lands in `dest`) for items whose name is free there; taken names are left out.
fn free_targets(items: &[PathBuf], dest: &Path) -> Vec<(PathBuf, PathBuf)> {
    let landing = |p: &PathBuf| Some((p.clone(), dest.join(p.file_name()?)));
    items
        .iter()
        .filter_map(landing)
        .filter(|(_, to)| !to.exists())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::listing::tests::TempDir;
    use std::fs;

    const HIDE: Ui = Ui::Hide;

    fn file(dir: &Path, name: &str, text: &str) -> PathBuf {
        let path = dir.join(name);
        fs::write(&path, text).unwrap();
        path
    }

    #[test]
    fn new_folder_creates_a_directory() {
        let t = TempDir::new("fo-new");
        new_folder(&t.0, "made", HIDE).unwrap();
        assert!(t.0.join("made").is_dir());
    }

    #[test]
    fn rename_changes_the_name_and_undo_restores_it() {
        let t = TempDir::new("fo-rename");
        let a = file(&t.0, "a.txt", "x");
        let record = rename(&a, "b.txt", HIDE).unwrap();
        assert!(!a.exists() && t.0.join("b.txt").exists());
        undo(&record, Delete::Permanent, HIDE).unwrap();
        assert!(a.exists() && !t.0.join("b.txt").exists());
    }

    #[test]
    fn rename_onto_an_existing_name_never_overwrites() {
        let t = TempDir::new("fo-rename-clash");
        let a = file(&t.0, "a.txt", "a");
        file(&t.0, "b.txt", "b");
        assert!(rename(&a, "b.txt", HIDE).is_err());
        assert_eq!(fs::read_to_string(t.0.join("b.txt")).unwrap(), "b");
        assert!(a.exists());
    }

    #[test]
    fn copy_keeps_the_original_and_undo_removes_the_copy() {
        let t = TempDir::new("fo-copy");
        let from = t.0.join("from");
        let to = t.0.join("to");
        fs::create_dir_all(&from).unwrap();
        fs::create_dir_all(&to).unwrap();
        let a = file(&from, "a.txt", "one");
        let record = copy(std::slice::from_ref(&a), &to, HIDE).unwrap().unwrap();
        assert_eq!(fs::read_to_string(to.join("a.txt")).unwrap(), "one");
        assert!(a.exists());
        undo(&record, Delete::Permanent, HIDE).unwrap();
        assert!(!to.join("a.txt").exists() && a.exists());
    }

    #[test]
    fn copy_onto_an_existing_name_does_not_overwrite() {
        let t = TempDir::new("fo-copy-clash");
        let from = t.0.join("from");
        let to = t.0.join("to");
        fs::create_dir_all(&from).unwrap();
        fs::create_dir_all(&to).unwrap();
        let a = file(&from, "a.txt", "new");
        file(&to, "a.txt", "old");
        let record = copy(&[a], &to, HIDE).unwrap();
        assert_eq!(fs::read_to_string(to.join("a.txt")).unwrap(), "old");
        assert!(record.is_none());
    }

    #[test]
    fn move_relocates_and_undo_moves_back() {
        let t = TempDir::new("fo-move");
        let to = t.0.join("to");
        fs::create_dir_all(&to).unwrap();
        let a = file(&t.0, "a.txt", "m");
        let record = move_to(std::slice::from_ref(&a), &to, HIDE)
            .unwrap()
            .unwrap();
        assert!(!a.exists() && to.join("a.txt").exists());
        undo(&record, Delete::Permanent, HIDE).unwrap();
        assert!(a.exists() && !to.join("a.txt").exists());
    }

    #[test]
    fn permanent_delete_removes_files_and_folders() {
        let t = TempDir::new("fo-delete");
        let a = file(&t.0, "a.txt", "x");
        let dir = t.0.join("d");
        fs::create_dir_all(dir.join("inner")).unwrap();
        file(&dir, "f.txt", "y");
        delete(&[a.clone(), dir.clone()], Delete::Permanent, HIDE).unwrap();
        assert!(!a.exists() && !dir.exists());
    }

    #[test]
    fn deleting_a_missing_file_is_an_error() {
        let t = TempDir::new("fo-missing");
        assert!(delete(&[t.0.join("nope.txt")], Delete::Permanent, HIDE).is_err());
    }

    #[test]
    fn deleting_a_file_in_use_reports_and_keeps_it() {
        use std::os::windows::fs::OpenOptionsExt;
        let t = TempDir::new("fo-locked");
        let a = file(&t.0, "a.txt", "x");
        // Share mode 0 means no other process may open, rename or delete the file.
        let _held = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&a)
            .unwrap();
        let result = delete(std::slice::from_ref(&a), Delete::Permanent, HIDE);
        assert!(a.exists(), "a locked file must stay");
        assert!(result.is_err(), "the failure must be reported");
    }
}
