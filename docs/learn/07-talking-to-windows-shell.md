# Lesson 7: Talking to the Windows shell

## Shell items and PIDLs

Windows does not only know files by their path. The shell also knows desktop, Recycle Bin and "This PC", which have no path.
So it names everything with a PIDL, a small block of bytes that says where the item is.
`Pidl::parse` (`src/shell/menu.rs:31`) turns a path into a PIDL. The shell allocates the block, so we must free it.
`impl Drop for Pidl` (`src/shell/menu.rs:40`) does that, the same idea as lesson 5: Rust cleans up when the value goes out of scope.

## Asking the shell for the right-click menu

cairn does not draw the right-click menu. Windows builds it, and installed programs add their own entries.
`build` (`src/shell/menu.rs:69`) does these steps:

1. For items: `SHBindToParent` (`src/shell/menu.rs:94`) gives the folder object of the parent and the item's own short PIDL.
   `GetUIObjectOf` then asks that folder for the menu of those items.
2. For empty space: the folder itself is the target, so `CreateViewObject` (`src/shell/menu.rs:78`) gives the menu.
3. `QueryContextMenu` (`src/shell/menu.rs:106`) fills a popup menu we made. Each entry gets a number.

The tests at the bottom of the file build a menu without showing it and check it has entries.

## Showing it and running the choice

`show` (`src/shell/menu.rs:135`) puts the menu at the mouse with `TrackPopupMenuEx` (`src/shell/menu.rs:143`). It waits until you pick something or click away, then returns the number you picked.
`InvokeCommand` (`src/shell/menu.rs:161`) tells the shell to run that number. Afterwards the tab reads the folder again (`src/ui/tab.rs:271`).

## Message loops in plain terms

A window lives by a message loop: Windows posts messages ("mouse moved", "a menu is opening") and the window answers them.
While a popup menu is open, Windows runs its own small loop inside `TrackPopupMenuEx`.
That is why `show_menu` waits with `defer_in` (`src/ui/tab.rs:271`): the menu must not start in the middle of handling the click that asked for it.

Some submenus, such as "Send to", only fill themselves when Windows tells the window "a submenu is opening".
gpui owns cairn's window, so we cannot add that answer to its code.
Instead `SetWindowSubclass` (`src/shell/menu.rs:141`) puts a small hook in front of the window for as long as the menu is open.
The hook (`forward`, `src/shell/menu.rs:117`) hands those messages to the shell's menu object and passes everything else on.
It is removed right after the menu closes.

## Properties and Alt+Enter

`properties` (`src/shell/open.rs:14`) asks Windows to run the "properties" verb. The key is bound at `src/ui/app.rs:33` and handled at `src/ui/tab.rs:244`.
