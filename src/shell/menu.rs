use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{E_FAIL, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    CMF_NORMAL, CMINVOKECOMMANDINFO, DefSubclassProc, IContextMenu, IContextMenu2, IShellFolder,
    RemoveWindowSubclass, SHBindToObject, SHBindToParent, SHParseDisplayName, SetWindowSubclass,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreatePopupMenu, DestroyMenu, GetCursorPos, HMENU, SW_SHOWNORMAL, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, TrackPopupMenuEx, WM_DRAWITEM, WM_INITMENUPOPUP, WM_MEASUREITEM,
};
use windows::core::{Interface, PCSTR, PCWSTR, Result};

// Command ids the menu hands out; Windows adds its own on top of the first.
const FIRST_ID: u32 = 1;
const LAST_ID: u32 = 0x7FFF;

/// What the menu is for: the given items (all in one folder), or the folder itself when empty.
pub struct Target<'a> {
    pub folder: &'a Path,
    pub items: &'a [PathBuf],
}

/// A path as the shell knows it. Freed when dropped.
struct Pidl(*mut ITEMIDLIST);

impl Pidl {
    fn parse(path: &Path) -> Result<Pidl> {
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut pidl = std::ptr::null_mut();
        // SAFETY: `wide` ends in a zero and outlives the call; `pidl` is a valid place for the answer.
        unsafe { SHParseDisplayName(PCWSTR(wide.as_ptr()), None, &mut pidl, 0, None)? };
        Ok(Pidl(pidl))
    }
}

impl Drop for Pidl {
    fn drop(&mut self) {
        // SAFETY: the shell allocated this block with the COM allocator and nothing else frees it.
        unsafe { CoTaskMemFree(Some(self.0 as *const c_void)) };
    }
}

/// The menu the shell built, ready to show. Destroying the menu is its `Drop`.
pub struct Built {
    menu: HMENU,
    context: IContextMenu,
}

impl Built {
    #[cfg(test)]
    pub fn item_count(&self) -> i32 {
        // SAFETY: `menu` is a live menu owned by `self`.
        unsafe { windows::Win32::UI::WindowsAndMessaging::GetMenuItemCount(Some(self.menu)) }
    }
}

impl Drop for Built {
    fn drop(&mut self) {
        // SAFETY: the menu was created by `build` and is destroyed only here.
        unsafe { DestroyMenu(self.menu).ok() };
    }
}

/// Ask the shell for the context menu of the target and fill a popup menu with it. Does not show it.
pub fn build(hwnd: HWND, target: &Target) -> Result<Built> {
    super::fileop::init_com();
    let context = match target.items.first() {
        // The folder's own menu comes from a view of the folder, not from an item in its parent.
        None => {
            let pidl = Pidl::parse(target.folder)?;
            // SAFETY: `pidl` is a valid full item id list that lives until the end of the call.
            let folder: IShellFolder = unsafe { SHBindToObject(None, pidl.0, None)? };
            // SAFETY: plain COM call on a live folder object.
            unsafe { folder.CreateViewObject::<IContextMenu>(hwnd)? }
        }
        Some(first) => {
            let parent = first.parent().ok_or(E_FAIL)?;
            // The shell can only build one menu for items that share a parent folder.
            let pidls: Vec<Pidl> = target
                .items
                .iter()
                .filter(|p| p.parent() == Some(parent))
                .map(|p| Pidl::parse(p))
                .collect::<Result<_>>()?;
            let mut folder: Option<IShellFolder> = None;
            let mut children: Vec<*const ITEMIDLIST> = Vec::new();
            for pidl in &pidls {
                let mut child = std::ptr::null_mut();
                // SAFETY: `pidl` is valid; the child pointer points inside it, so it is used before `pidls` drops.
                let parent_folder: IShellFolder =
                    unsafe { SHBindToParent(pidl.0, Some(&mut child))? };
                folder.get_or_insert(parent_folder);
                children.push(child as *const ITEMIDLIST);
            }
            let folder = folder.ok_or(E_FAIL)?;
            // SAFETY: `children` points into `pidls`, which are still alive.
            unsafe { folder.GetUIObjectOf::<IContextMenu>(hwnd, &children, None)? }
        }
    };
    // SAFETY: plain calls; the menu is destroyed by `Built::drop`, or here when the query fails.
    unsafe {
        let menu = CreatePopupMenu()?;
        if let Err(e) = context
            .QueryContextMenu(menu, 0, FIRST_ID, LAST_ID, CMF_NORMAL)
            .ok()
        {
            DestroyMenu(menu).ok();
            return Err(e);
        }
        Ok(Built { menu, context })
    }
}

// The "Send to" and "Open with" submenus fill themselves when Windows tells the menu's owner a
// submenu is opening. gpui owns the window, so for the length of the menu this hook passes those
// messages on to the shell's menu object.
unsafe extern "system" fn forward(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    data: usize,
) -> LRESULT {
    if matches!(msg, WM_INITMENUPOPUP | WM_DRAWITEM | WM_MEASUREITEM) {
        // SAFETY: `data` is the address of the `IContextMenu` that `show` keeps alive while this hook is installed.
        let context = unsafe { &*(data as *const IContextMenu) };
        if let Ok(menu2) = context.cast::<IContextMenu2>() {
            // SAFETY: plain COM call forwarding the message's own arguments.
            if unsafe { menu2.HandleMenuMsg(msg, wparam, lparam) }.is_ok() {
                return LRESULT(if msg == WM_INITMENUPOPUP { 0 } else { 1 });
            }
        }
    }
    // SAFETY: passes the unchanged message on to the window's normal handling.
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

const HOOK_ID: usize = 1;

/// Show the menu at the mouse and run the command the user picks. Returns true when a command ran.
/// `client` is a position in the window's pixels; None puts the menu at the mouse pointer.
pub fn show(hwnd: HWND, target: &Target, client: Option<(i32, i32)>) -> Result<bool> {
    let built = build(hwnd, target)?;
    let mut at = POINT::default();
    match client {
        Some((x, y)) => {
            at = POINT { x, y };
            // SAFETY: `at` is a valid place for the answer and `hwnd` is our window.
            unsafe { ClientToScreen(hwnd, &mut at).ok()? };
        }
        // SAFETY: `at` is a valid place for the answer.
        None => unsafe { GetCursorPos(&mut at)? },
    }
    // SAFETY: the hook is removed below, before `built` (which its data points into) can drop.
    let hooked = unsafe {
        SetWindowSubclass(
            hwnd,
            Some(forward),
            HOOK_ID,
            &built.context as *const IContextMenu as usize,
        )
    }
    .as_bool();
    // SAFETY: `menu` is live and `hwnd` is the window that owns it.
    let chosen = unsafe {
        TrackPopupMenuEx(
            built.menu,
            (TPM_RETURNCMD | TPM_RIGHTBUTTON).0,
            at.x,
            at.y,
            hwnd,
            None,
        )
    };
    if hooked {
        // SAFETY: removes the hook installed above.
        unsafe { RemoveWindowSubclass(hwnd, Some(forward), HOOK_ID).ok().ok() };
    }
    let id = chosen.0 as u32;
    if id == 0 {
        return Ok(false);
    }
    let info = CMINVOKECOMMANDINFO {
        cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32,
        hwnd,
        // The command is passed as its number, disguised as a text pointer.
        lpVerb: PCSTR((id - FIRST_ID) as usize as *const u8),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: `info` is fully set up and the verb is a number, not a pointer that is read.
    unsafe { built.context.InvokeCommand(&info)? };
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::{Target, build};
    use crate::model::listing::tests::TempDir;
    use std::fs;
    use windows::Win32::Foundation::HWND;

    #[test]
    fn menu_for_a_file_has_items() {
        let dir = TempDir::new("menu-file");
        let file = dir.0.join("a.txt");
        fs::write(&file, b"x").unwrap();
        let built = build(
            HWND::default(),
            &Target {
                folder: &dir.0,
                items: &[file],
            },
        )
        .unwrap();
        assert!(built.item_count() > 0);
    }

    #[test]
    fn menu_for_the_folder_background_has_items() {
        let dir = TempDir::new("menu-background");
        let built = build(
            HWND::default(),
            &Target {
                folder: &dir.0,
                items: &[],
            },
        )
        .unwrap();
        assert!(built.item_count() > 0);
    }

    #[test]
    fn missing_item_is_an_error() {
        let dir = TempDir::new("menu-missing");
        let gone = dir.0.join("gone.txt");
        assert!(
            build(
                HWND::default(),
                &Target {
                    folder: &dir.0,
                    items: &[gone]
                }
            )
            .is_err()
        );
    }
}
