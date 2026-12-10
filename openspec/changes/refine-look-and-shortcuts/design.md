# Design

## Context

- See proposal.md for why.
- Shortcuts today:
  - Every shortcut is a GPUI action declared with `actions!` in `src/ui/app.rs:14-22`.
  - Keys are bound once with `cx.bind_keys` (`app.rs:24-54`), in the contexts "Explorer" and "Tab".
  - The handlers are `on_action` in `src/ui/tab.rs:634-659`.
- GPUI can load bindings while cairn runs:
  - `KeyBinding::load(keystrokes, action, context, ...)` takes keys as text (gpui-pre `keymap/binding.rs:51`).
  - `cx.clear_key_bindings()` and `cx.bind_keys()` replace the whole set (`app.rs:2995-3001`).
  - `cx.build_action(name, None)` turns a name into an action (`app.rs:3047`).
- Selection lives in `FolderRows` (`src/ui/rows.rs:25-41`): a set of selected names, an anchor and a cursor, with `move_cursor(Step, extend)` and `click_row(row, ctrl, shift)`.
- Backdrop today:
  - `src/shell/appearance.rs` sets acrylic with `DWMWA_SYSTEMBACKDROP_TYPE = 3` and extends the frame 1px at the bottom.
  - DWM draws that backdrop solid when Windows' Transparency effects is off (seen on this machine, setting 0).
- There is no settings file today.

## Goals / Non-Goals

**Goals:**
- A backdrop that does not depend on the Windows setting, plus cairn's own switch.
- One settings file for that switch and for shortcut overrides.
- Shortcuts that are data, with Excel-style defaults and keyboard multi-select.
- A clearer look built from a small token set.

**Non-Goals:**
- A graphical shortcut editor. Editing happens in the settings file; F1 shows the result. A recorder can come later if the file proves awkward.
- Chords (Excel's Alt-key ribbon sequences such as Alt, H, D). GPUI supports multi-key bindings, but no command here needs one.
- Redo (Ctrl+Y), because cairn's undo keeps only the last operation.
- Live update of the theme when Windows' light/dark mode changes.

## Decisions

### Backdrop without the Windows setting
DWM's system backdrops (Mica, acrylic) obey the Transparency effects setting, so they cannot bypass it. Two ways remain. The first group's first task is to try them in this order, with the setting off, and keep the first that works:

1. **Undocumented acrylic accent:** `SetWindowCompositionAttribute` with `ACCENT_ENABLE_ACRYLICBLURBEHIND` (4) and a tint colour. Older apps used this for acrylic. Whether DWM respects the Windows setting for it on build 26300 is unknown; the spike finds out.
2. **Plain see-through:** keep GPUI's transparent swap chain and the extended frame, with no system backdrop. What is behind cairn shows through, unblurred. To keep text readable, the chrome gets a tint layer of about 0.80–0.85 alpha and the list layer about 0.90.

Which path runs is chosen when the window opens, from the registry value `EnableTransparency`:
- Setting on: keep the documented `DWMSBT_TRANSIENTWINDOW` acrylic.
- Setting off: use path 1, or path 2 if path 1 does not work.

cairn's own `transparency: false` sets no backdrop and uses solid theme colours. This switch exists because some people turn the Windows setting off for readability, and cairn now ignores that setting.

Alternative rejected: always using the undocumented call. It is undocumented, and Windows 11 has a supported way when the setting is on.

### Settings file
- `%APPDATA%\cairn\settings.json`, plain JSON read with serde:
  `{ "transparency": true, "shortcuts": { "ctrl-d": "delete", "f9": null } }`
- Keys use GPUI's keystroke text (`ctrl-shift-n`, `alt-enter`, `f8`, `menu`), so cairn needs no key parser of its own.
- JSON over TOML: serde_json is already in the build as a dependency of a dependency, and GPUI's own keymap format is JSON. JSON has no comments, so the example file explains itself through the command names it uses.
- Reading never fails cairn's start: every problem becomes a message, collected in a list, and shown as a dismissible bar above the file list.
- Reload: when cairn's window becomes active, cairn compares the file's modified time with the last load and reloads if it changed. This needs no file watcher thread.

### Shortcuts as data
- `src/model/keymap.rs` holds the default table as `(keys, command name)` pairs, and the merge with user overrides as a pure function, which is unit tested:
  - a user key replaces that key's default binding;
  - `null` removes it;
  - an unknown command or a bad key becomes an error entry.
- `src/ui/app.rs` maps each command name to its GPUI action and applies the merged list with `clear_key_bindings` and `bind_keys`, using `KeyBinding::load` for text keys.
- Command names use snake_case and do not change, because users' files depend on them. Every action gets one, and a test checks that every default names a real action.

### Excel-style selection
- **Rows state:** `FolderRows` gains a mode of `Normal`, `Add` or `Extend`, plus two new `Step` variants, `First` and `Last`.
- **Moving in a mode:**
  - In `Add` mode, moving changes only the cursor, and Space toggles the item under it.
  - In `Extend` mode, plain moves behave as if Shift were held.
- **Commands:**
  - `select_one` clears the selection and selects the cursor.
  - `toggle_selection` flips the cursor item and moves the anchor there.
- **Ending a mode:** Escape ends a mode before it cancels anything else.
- **Selection model:**
  - Excel's Ctrl+Space selects a column. A file list has no use for that, so Ctrl+Space toggles the current item as in Windows Explorer.
  - Ctrl+arrow jumps to the edge as in Excel, not "move without selecting" as in Explorer; add-to-selection mode covers that.
- **Key conflicts:** F5 stays refresh, Windows' convention, rather than Excel's Go To. Ctrl+G is Go To.

### Look
- **Token set:** `src/ui/tokens.rs` holds one small set of tokens, mapped from the astryx foundations to Windows 11:
  - spacing on a 4px scale: 4, 8, 12, 16, 24;
  - type: caption 12, body 14, subtitle 16 semibold;
  - corner radii: 4 for controls, 8 for panels;
  - one elevation shadow for menus and dialogs;
  - colour roles: surface, layer, text, secondary text, accent, focus, danger.
- **Rule:** views use only these tokens, so later changes happen in one file.
- **Rows:**
  - Rows are 32px high, Windows 11 Explorer's default row height.
  - Sizes are right-aligned, in KB/MB/GB.
  - Type comes from the extension, with an icon per broad kind: folder, image, video, audio, archive, code, document, executable, other.
  - No cards. astryx's rule for dense data is rows.
- **Status bar:** a 28px status bar shows the item count, the selected count with total size, and the mode label.
- **Focus:** a 2px accent focus ring on the focused control.
- **Checking the look:** the lead takes screenshots after each look task and reviews them against astryx's review checklist (`astryx docs is-my-code-good`): app fit, states, contrast and focus.

## Risks / Trade-offs

- [The undocumented accent may break in a Windows update, or be ignored when the setting is off] → The spike checks it first, plain see-through is the fallback, and cairn's own switch turns both off.
- [Unblurred see-through can make text hard to read over busy windows] → Strong tint layers, and a contrast test over black and white backdrops.
- [A user binds a key that text boxes need, such as Space or Backspace, and cannot type it] → Bindings apply in the "Tab" (file list) context, and text inputs keep their own keys first. A test covers Space in the filter box.
- [Reload on focus misses an edit saved while cairn has focus] → Rare, because the file is edited in another app. F1's list also reloads.
- [Excel users expect Ctrl+Space to select a column] → Documented in the F1 list and the lesson.

## Migration Plan

- cairn needs no settings file: missing means defaults.
- Rollback means reverting the branch. A settings file left in AppData does no harm.

## Open Questions

- Resolved by the 1.1 spike (2026-12-10, Windows Transparency off): **path 2, plain see-through, ships.**
  - Accent (path 1): cairn's window did not appear in the screenshot at all; GPUI's composition swap chain draws nothing under the accent, as feared. Dropped, together with the user32 lookup.
  - Plain: the windows behind show through, sharp, not blurred. At chrome 0.82 and list 0.90, text behind is visible but faint. Raise the list to 0.94 and the chrome to 0.86 so file names stay readable over busy windows; the contrast test checks it.
  - DWM acrylic with the setting off: opaque grey, as expected.
