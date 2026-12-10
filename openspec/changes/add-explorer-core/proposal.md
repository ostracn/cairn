# Proposal

## Why

cairn is a Windows file explorer written in Rust, meant to be light, fast and safe, and later to show git repositories (status, commits, PRs) inside the explorer. Before any git work it needs a solid explorer core that people can use every day. The project is also a learning project: each step ships a short lesson on the Rust it uses.

## What Changes

- New Rust application `cairn` (Windows 10/11, x64) with a GPU-drawn UI built on GPUI.
- Browse folders: drives and known folders sidebar, address bar, back/forward/up, a sortable details view that stays fast on folders with 100,000+ entries, hidden-file toggle, tabs.
- Open files and folders: folders open in cairn; files open with their Windows default app.
- File operations through Windows itself: new folder, rename, copy, cut/paste, delete to Recycle Bin, permanent delete with confirmation, and undo where Windows supports it. Copy and paste work both ways with Windows Explorer.
- Search: instant name filter for the current folder, and a cancellable recursive name search under it.
- Windows integration: the real Windows right-click menu (so every installed app's entries appear) and the real Properties dialog.
- A `docs/learn/` folder with one short lesson per milestone step.

Out of scope for this change, each named so it is a choice and not a gap: git features (next change), drag and drop, file previews and thumbnails, native file-type icons, automatic refresh when files change on disk (manual and after-operation refresh only), split panes, network locations beyond what a typed UNC path gives, settings UI, installer, Linux/macOS.

## Capabilities

### New Capabilities
- `file-browsing`: Navigating folders and drives, listing and sorting entries, showing hidden items, and tabs.
- `file-operations`: Opening, creating, renaming, copying, moving and deleting files and folders, including clipboard exchange with other Windows apps.
- `file-search`: Filtering the current folder by name and searching below it recursively.
- `shell-integration`: Showing the Windows right-click menu and Properties dialog for selected items.

### Modified Capabilities
<!-- None: the project has no specs yet. -->

## Impact

- New code: a Cargo binary crate at the repo root (`Cargo.toml`, `src/`), plus `docs/learn/`.
- New dependencies: `gpui-kit` (UI components; pins Zed's GPUI snapshot `gpui-pre`), `windows` (Microsoft's Windows API bindings), `tempfile` (tests only).
- Build needs the MSVC Rust toolchain (installed: stable 1.100.1, x86_64-pc-windows-msvc) and Visual Studio build tools (installed).
- No network access, no data leaves the machine.
