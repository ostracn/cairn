# Tasks

## 1. Settings file and backdrop

- [x] 1.1 Spike: with Windows Transparency effects off, try the undocumented acrylic accent, then plain see-through, as in design.md. Record which one shows the content behind cairn, from the lead's screenshots, in design.md
- [x] 1.2 Add `src/model/settings.rs`: read `%APPDATA%\cairn\settings.json` with serde into `transparency` (default true) and `shortcuts` (key to command or null). Collect every problem as a message instead of failing. Unit-test a missing file, broken JSON (line and column in the message), wrong types and unknown fields
- [x] 1.3 Apply the backdrop chosen in 1.1 when Windows' setting is off, keep DWM acrylic when it is on, and use a solid window when cairn's `transparency` is false. Log failed DWM calls. Verify with lead screenshots in all three cases
- [x] 1.4 Show settings problems in a dismissible bar above the file list; verify with a headless test using a broken file

## 2. Design tokens and look

- [x] 2.1 Add `src/ui/tokens.rs` with the spacing, type, radius, elevation and colour-role tokens from design.md, and switch `theme.rs`, `app.rs`, `tab.rs` and `rows.rs` to use only them; verify that no raw pixel or colour literals remain in views (grep) and that the build passes
- [x] 2.2 Rows: 32px height, right-aligned human-readable sizes, a type from the extension, icons per kind; unit-test the size formatting and kind mapping
- [x] 2.3 Empty-folder, unreadable-folder and no-results messages in the list area; verify with headless tests
- [x] 2.4 A 2px accent focus ring on the address bar, filter box, file list and sidebar; extend the contrast test to the focus ring (3:1) and to icons; verify with a lead screenshot
- [x] 2.6 Font: check what name GPUI's `all_font_names()` really lists for Segoe UI Variable (`theme.rs` compares against "Segoe UI Variable Text", which may never match, so cairn may silently fall back). Use Segoe UI Variable, falling back to Segoe UI. Use one type scale from tokens (caption 12, body 14, subtitle 16 semibold) everywhere, with secondary text colour for the Type, Size and Modified columns and the sidebar section labels. Log the chosen font once at start-up
- [x] 2.7 File list: column order Name, Date modified, Type, Size as in Windows Explorer. Name stretches to fill the width, the other columns are fixed. Long names are cut with an ellipsis. Dates use the user's short date and time format. The header is quiet (secondary text, no filled bar, a sort arrow on the sorted column only). Hover is a faint layer. Selection is an accent-tinted fill with 4px radius, inset 4px from the list edges. There are no grid lines. Folders come first
- [x] 2.8 Chrome: the sidebar has section labels, icons and a selected item with a 3px accent pill on the left. The selected tab joins the toolbar surface below it, and the other tabs are quiet. Toolbar buttons are 32px square with 4px radius and a hover layer. The address bar and filter box share one height (32px) with 4px radius and a 1px bottom stroke that turns accent on focus
- [x] 2.5 Lead screenshot review against the astryx review checklist (app fit, states, contrast, focus); fix what it finds

## 3. Status bar and accessible names

- [ ] 3.1 Status bar with the item count, selected count with total size, and mode label; unit-test the text it builds
- [ ] 3.2 Give every control an accessible name, including back, forward, up, refresh, new tab, close tab and the address bar; verify with the lead's UI Automation check that no button, edit or tab item has an empty name

## 4. Shortcuts as data

- [ ] 4.1 Add `src/model/keymap.rs`: the default table from the keyboard-shortcuts spec and a pure `merge(defaults, overrides)` that returns bindings plus error messages; unit-test replace, add, `null` removal, unknown command and bad key
- [ ] 4.2 Give every action a stable command name and build the GPUI bindings from the merged table with `KeyBinding::load`, replacing the fixed list in `app.rs`; test that every default names a real action and that every action has at least one default
- [ ] 4.3 Reload when cairn's window becomes active and the file's modified time changed; verify with a headless test that changes the file and triggers activation
- [ ] 4.4 Make sure text inputs keep their own keys (Space, Backspace, Home, End, Ctrl+A) when a binding uses them; verify with a headless test typing in the filter box

## 5. Excel-style selection

- [ ] 5.1 Add `First` and `Last` steps with move and extend commands (Ctrl+Up/Down/Home/End, with Shift to extend); headless tests on a 500-item folder
- [ ] 5.2 `select_one` (Shift+Space) and `toggle_selection` (Ctrl+Space); headless tests
- [ ] 5.3 Add-to-selection mode (Shift+F8, Space toggles) and extend mode (F8), ended by the same key or Escape, with the status bar label; headless tests for every scenario in the spec
- [ ] 5.4 New commands: `open_in_new_tab`, `go_to`, `find`, `context_menu`, `back`, `forward`, `previous_tab`; headless tests where they don't need the Windows shell

## 6. Shortcut list and lessons

- [ ] 6.1 F1 shows each command with its keys, marks user-set keys, and has an "Open settings file" button that creates the file with a working example if missing; headless test for the list contents
- [ ] 6.2 Write `docs/learn/09-settings-and-shortcuts.md` (serde, the merge function, GPUI actions and key contexts) and `docs/learn/10-design-tokens.md` (tokens, contrast, focus); verify the file:line pointers

## 7. Integration checks

- [ ] 7.1 `cargo clippy --all-targets -- -D warnings` and `cargo test` pass
- [ ] 7.2 Add the new scenarios to a `checks.md` table as in add-explorer-core, citing tests or listing hand checks
- [ ] 7.3 Update the README: settings file, the shortcut table, and the transparency switch

## Workflow follow-up

- Run the Inspector on the branch, then open a pull request based on `feat/explorer-core`.
- Archive both changes after merge.
