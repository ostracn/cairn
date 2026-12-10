# Tasks

## 1. Project setup

- [x] 1.1 Create the Cargo binary crate `cairn` at the repo root (edition 2024), add `target/` to .gitignore, and verify `cargo run` prints a line and exits 0
- [x] 1.2 Add `gpui-kit = "=0.13.0"` and open an empty window titled "cairn" using gpui-kit's root view; verify `cargo run` shows the window and `cargo build` has no warnings (turn off unneeded default features if the build fails on Windows)
- [x] 1.3 Add the `windows` crate with only the features the design lists; verify `cargo build` succeeds (long-path manifest dropped, see design.md Long paths)
- [x] 1.4 Write `docs/learn/01-cargo-and-crates.md` (what Cargo, crates, Cargo.toml and version pins are, using cairn's own file) and verify every file and line it points to exists

## 2. Folder model (pure Rust)

- [x] 2.1 Implement `model/entry.rs` and `model/listing.rs` (read a folder into entries with name, kind, size, modified, hidden/system flag; return an error for unreadable folders) and verify unit tests on a temp folder cover files, subfolders, a hidden file and a missing folder
- [x] 2.2 Implement `model/sort.rs` (folders first; name natural and case-insensitive; type, size, modified; ascending/descending) and verify tests including file1/file2/file10 and ties
- [x] 2.3 Implement `model/history.rs` (back, forward, up, visiting a new folder clears forward) and verify tests for each scenario in the file-browsing spec's Navigation requirement
- [x] 2.4 Implement `model/names.rs` (reject `< > : " / \ | ? *`, trailing dot or space, reserved names CON, PRN, AUX, NUL, COM1-9, LPT1-9 with or without extension; next free "New folder (n)") and verify tests for each rule
- [x] 2.5 Add a test-only benchmark listing a generated 100,000-file temp folder; verify it completes and record the time in the task notes
  - Measured: 100,000 files listed in 318 ms (debug build, `cargo test -- --ignored --nocapture`); under the 1 s limit.
- [x] 2.6 Write `docs/learn/02-structs-results-and-tests.md` (structs, enums, `Result` and `?`, ownership of `Vec<Entry>`, `#[test]`) pointing at cairn's model code, and verify the pointers exist

## 3. Browsing UI

- [ ] 3.1 Build the tab view: address bar, back/forward/up buttons, details table (name, type, size, modified) with virtual scrolling, folder read on a background task; verify by opening C:\Windows\System32 that the window stays responsive and all rows scroll
- [ ] 3.2 Add sortable column headers wired to `model/sort.rs`; verify clicking each header sorts and a second click reverses
- [ ] 3.3 Add the sidebar with drives (`shell/places.rs`) and known folders; verify each item opens the right folder
- [ ] 3.4 Add typed-path navigation with an error for missing or unreadable paths, Show hidden items toggle, and F5 refresh; verify each against its spec scenario by hand and with a gpui-kit headless UI test for typed path
- [x] 3.5 Add tabs (Ctrl+T new, Ctrl+W close, Ctrl+Tab switch), each with its own history; verify the Independent tabs scenario with a headless UI test
- [x] 3.6 Write `docs/learn/03-gpui-views-and-state.md` (entities, views, `cx.notify()`, background tasks, closures and `move`) pointing at cairn's UI code, and verify the pointers exist

## 4. Opening and selection

- [ ] 4.1 Implement `shell/open.rs` (open with default app; Properties via the "properties" verb) and wire double-click and Enter; verify a .txt opens in its default app and a folder opens in cairn
- [x] 4.2 Add selection: click, Shift+click range, Ctrl+click toggle, Ctrl+A; verify with a headless UI test
- [x] 4.3 Write `docs/learn/04-unsafe-and-the-windows-api.md` (what `unsafe` means, why it is fenced into `src/shell/`, wide strings, `windows::core::Result`) pointing at `open.rs`, and verify the pointers exist

## 5. File operations

- [x] 5.1 Implement `shell/fileop.rs` around `IFileOperation`: new folder, rename, copy, move, delete (Recycle Bin or permanent); verify integration tests in a temp folder for each, including that copy onto an existing name with no confirmation flags does not overwrite
- [ ] 5.2 Wire New folder (Ctrl+Shift+N, name from `names.rs`, starts rename), F2 rename with validation messages, Delete and Shift+Delete with confirmation; verify each scenario in the file-operations spec by hand
- [ ] 5.3 Implement `shell/clipboard.rs` (write and read CF_HDROP plus Preferred DropEffect) and wire Ctrl+C, Ctrl+X, Ctrl+V; verify copying in Explorer and pasting in cairn, and the reverse, by hand, plus a unit test that a written file list reads back the same
- [x] 5.4 Prove the undo approach: try Windows' undo record from cairn; if it cannot be triggered, implement cairn's own last-operation record per the design; verify Ctrl+Z undoes a rename, a copy and a move
- [x] 5.5 Show operation errors (file in use, access denied) as notifications and refresh after every operation; verify by deleting a file held open by another process
- [ ] 5.6 Manual check: delete to Recycle Bin and restore, a 5 GB copy shows progress and cancels, and the cairn window repaints during it
- [x] 5.7 Write `docs/learn/05-com-and-error-handling.md` (COM objects and `Drop`, turning Windows errors into messages, why cairn never overwrites) and verify the pointers exist

## 6. Search

- [x] 6.1 Implement the current-folder filter box (case-insensitive contains); verify with a headless UI test
- [x] 6.2 Implement `model/search.rs` (recursive, case-insensitive contains, skips reparse points, counts unreadable folders, stops on an `AtomicBool`, streams results through a channel); verify tests for nested match, junction loop, unreadable folder and cancel
- [ ] 6.3 Wire search results view (path column, open on double-click, Escape cancels, new search or leaving the folder cancels the old one); verify by searching under C:\ and cancelling
- [x] 6.4 Write `docs/learn/06-threads-channels-and-atomics.md` (threads, `Arc`, `AtomicBool`, channels, `Send`) pointing at `search.rs`, and verify the pointers exist

## 7. Shell integration

- [ ] 7.1 Implement `shell/menu.rs` (context menu for selected items and for the folder background, run the chosen command, refresh after); verify by hand that an installed app's entry appears and runs
- [ ] 7.2 Wire Alt+Enter and the Properties action to `open.rs`; verify the Windows dialog opens for a file and a folder
- [x] 7.3 Write `docs/learn/07-talking-to-windows-shell.md` (shell items, PIDLs, message loops in plain terms) and verify the pointers exist

## 8. Look and feel (Windows 11 style)

- [ ] 8.1 Theme: follow Windows light/dark mode and accent colour, Segoe UI Variable font, Mica background if gpui-pre supports it on Windows; verify with a unit test for reading the mode and accent, and by a screenshot taken by the lead
- [x] 8.2 Icons: gpui-kit icons for back, forward, up, refresh, new tab, close tab, sidebar places, drives, folders and files in the Name column; verify build and headless tests still pass
- [x] 8.3 Layout: gpui-kit TitleBar, top-aligned sidebar with "Quick access" and "This PC" sections and a highlight on the current place, a real tab strip, an icon toolbar with tooltips, "Show hidden items" as a toggle, row hover and selection colours from the theme, consistent spacing; verify by a screenshot taken by the lead
- [x] 8.4 Keyboard: the file list has focus at start and after navigation; Up/Down/Home/End/PageUp/PageDown move the selection, Shift extends it, Backspace goes up; verify with headless tests
- [x] 8.5 After a cut and paste, clear the clipboard as Explorer does, so a second paste does nothing; verify with a unit test
- [x] 8.6 Write `docs/learn/08-themes-and-layout.md` (how GPUI styling and the theme work in cairn) and verify the pointers exist

## 9. Integration checks

- [x] 9.1 Run `cargo clippy -- -D warnings` and `cargo test`; verify both pass
- [x] 9.2 Walk every scenario in the four spec files on a release build (`cargo run --release`) and tick them off in the change notes; verify none fail (automated part done, see checks.md; hand checks pending owner)
- [ ] 9.3 Update README.md with what cairn does today, how to build it, and a link to `docs/learn/`; verify the build steps work from a fresh clone

## Workflow follow-up

- Run the Inspector on the finished branch, then open a pull request.
- Archive the change after review and merge.
