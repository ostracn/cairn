# Design

## Context

The repo holds only a README and licence; this change creates the application. See proposal.md for scope. Requirements are in `specs/`. The owner is new to Rust, so the structure favours code a beginner can read, and every task group ships a lesson.

Toolchain on the build machine: Rust stable 1.100.1, target x86_64-pc-windows-msvc, Visual Studio 2019 and 2022 build tools.

## Goals / Non-Goals

**Goals:**
- Pure-Rust logic (listing, sorting, search, history) kept apart from Windows calls and UI, so it can be unit-tested without a window.
- Every change to files goes through Windows' own file engine, so cairn gets Windows' safety rules, dialogs and undo for free.
- `unsafe` code (Windows API calls) only in one module, each block with a one-line reason.

**Non-Goals:**
- Beating Windows Explorer benchmarks in this change. `std::fs::read_dir` is the listing engine; faster kernel calls come later only if measured to be needed.

## Decisions

### UI: gpui-kit 0.13 (which pins Zed's `gpui-pre` 0.3.16), not the standalone `gpui` 0.3 crate
gpui-kit already has the parts an explorer needs: a virtual-scrolling table with sortable, resizable columns, tabs, sidebar, breadcrumb, text input, menus, dialogs, notifications, title bar, and a diff view for the later git work. It also gives AccessKit accessibility and headless UI tests. It is used by shipping Windows file managers (rustyfiles), and Arke and Argus build on the same `gpui-pre` engine.
- Alternative: standalone `gpui` 0.3 with our own widgets. More code to write for no gain at this stage.
- Pin exact versions (`=0.13.0`); upgrade deliberately, because both crates are pre-1.0 and break APIs.

### Windows API: Microsoft's `windows` crate
Used for: `IFileOperation` (copy, move, rename, delete, new folder), `ShellExecuteExW` (open, Properties via the "properties" verb), `IContextMenu` from `SHCreateDefaultContextMenu` (right-click menu), the clipboard (`CF_HDROP` file lists plus the "Preferred DropEffect" format that says copy or cut), `SHGetKnownFolderPath` (sidebar folders), `GetLogicalDrives` (drives).
- Why `IFileOperation` over `std::fs` for changes: it gives the Windows conflict dialog (never silently overwrite), progress with cancel, Recycle Bin, long-path handling and undo. Writing these ourselves would be thousands of lines and less safe.
- `std::fs` is still used for reading (listing, metadata, search).

### Module layout (one binary crate)
```
src/main.rs          start the app, open the window
src/model/           pure Rust, no Windows or UI types, unit-tested
  entry.rs           Entry struct (name, kind, size, modified, hidden)
  listing.rs         read a folder into Vec<Entry>
  sort.rs            sort keys, natural (number-aware) name compare
  history.rs         back/forward stack for a tab
  search.rs          recursive name search with a cancel flag
  names.rs           Windows file-name validation, "New folder (n)" naming
src/shell/           all unsafe Windows calls live here
  fileop.rs          IFileOperation wrapper: copy, move, rename, delete, new folder, undo
  open.rs            ShellExecuteExW: open, properties
  menu.rs            Windows context menu
  clipboard.rs       file list on the Windows clipboard
  places.rs          drives and known folders
src/ui/              GPUI views
  app.rs             window, tabs, keyboard shortcuts
  tab.rs             one tab: address bar, sidebar, table, filter, search results
docs/learn/          one lesson per task group
```
- Alternative: a Cargo workspace with several crates. Not needed yet; split when the git work arrives if compile times hurt.

### Threads
Folder reads and searches run on a background executor (`cx.background_spawn`) and send results back to the UI. A search holds an `Arc<AtomicBool>` cancel flag checked once per folder. Shell calls that show Windows dialogs run on the UI thread, because those COM objects need a single-threaded apartment; `IFileOperation` shows its own progress window and keeps pumping messages, so the cairn window still repaints.

### Undo
`IFileOperation` can record undo data (`FOFX_ADDUNDORECORD`), which puts cairn's operation on Windows' shared undo stack. Ctrl+Z asks Windows to undo the last operation. If testing shows Windows' undo stack cannot be reached from a third-party app, fall back to cairn keeping its own record of its last operation and reversing it with another `IFileOperation` (rename back, move back, restore from Recycle Bin is excluded). This is the one uncertain area; task 5.4 settles it first.

### Look: Windows 11 style
cairn replaces Explorer, so it follows Windows: light or dark from the Windows app mode setting, the user's Windows accent colour for selection and focus, the Segoe UI Variable font, Mica window background where gpui-pre supports it, Lucide icons from gpui-kit for toolbar, sidebar, folders, files and drives, and gpui-kit's own TitleBar, Sidebar and tab components instead of plain buttons. The owner chose the translucent Windows 11 look: the window asks gpui-pre for a non-opaque background (so the swap chain keeps alpha), then `src/shell/appearance.rs` sets DWM acrylic (DWMSBT_TRANSIENTWINDOW) and extends the frame into the client area; gpui's own Blurred uses the old accent call, which a composition window does not show, and Mica only tints with the wallpaper, window, title bar, sidebar and tab colours are transparent so Mica shows, and the file list sits on a more opaque layer. It is a theme, so it can be swapped.

### Context menu route
The menu comes from the parent folder's IShellFolder::GetUIObjectOf (items) or CreateViewObject (background), not SHCreateDefaultContextMenu: same menu, fewer moving parts. Submenus such as Send to need IContextMenu2::HandleMenuMsg, so the cairn window is subclassed only while the menu is open.

### Search does not follow links
Recursive search skips any directory entry with the reparse-point attribute (symlinks and junctions). This prevents loops and keeps it from wandering onto other drives.

### Long paths
No `longPathAware` manifest: gpui-pre-platform 0.3.16 always embeds its own Windows manifest, and a second one fails to link (CVT1100 duplicate resource). Reading through `std::fs` still works on long paths, because the standard library adds the `\\?\` prefix itself (Rust std `sys/path/windows.rs`, `maybe_verbatim`). `IFileOperation` stays limited to 260-character paths unless Windows long paths are on and the app is long-path aware. Follow-up: propose adding `longPathAware` to gpui's manifest upstream.

### Teaching
Each task group ends with a lesson in `docs/learn/NN-topic.md`: the Rust ideas that group used, pointing at the real lines in cairn, in plain language for a beginner. No lesson repeats an earlier one.

## Risks / Trade-offs

- [gpui-pre and gpui-kit are pre-1.0 and change APIs] → exact version pins; upgrade in its own change.
- [gpui-kit's default features include web and Linux options that might not build on Windows] → task 1.2 builds the kit's hello-world first and turns off unneeded default features if it fails.
- [COM and `unsafe` code is easy to get wrong] → all of it in `src/shell/`, small functions, each `unsafe` block commented with why it is sound, tests that run real operations in temp folders.
- [Shell tests touch the real Recycle Bin] → automated tests use permanent delete inside a temp folder; Recycle Bin delete is checked by hand (task 5.6).
- [`std::fs::read_dir` is slower than kernel enumeration on 100k+ folders] → measure in task 2.5; switch only if the 100k-file listing takes over a second.
- [No automatic refresh] → listing can go stale until F5; a file watcher is a later change.
