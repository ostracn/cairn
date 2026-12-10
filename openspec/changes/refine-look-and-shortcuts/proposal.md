# Proposal

## Why

cairn's glass backdrop disappears when Windows' "Transparency effects" setting is off, the layout still looks plain, and its shortcuts are fixed in code. The owner wants cairn to stay translucent whatever the Windows setting, look more polished, and let people rebind every shortcut, with defaults modelled on Excel's keys.

## What Changes

- cairn draws its translucent backdrop even when Windows' Transparency effects setting is off, and gets its own on/off setting so people who need a solid window can still have one.
- A settings file at `%APPDATA%\cairn\settings.json` holds that switch and the user's shortcut overrides. cairn creates no file until the user asks to edit settings, and a broken file never stops cairn from starting.
- The look is reworked around a small set of design tokens (spacing, type sizes, corner radii, elevation, colour roles) taken from the astryx design guidance and mapped to Windows 11: denser rows, right-aligned sizes, a status bar, file-type icons, a visible keyboard focus ring and clear empty/error states.
- Every control has an accessible name, including the seven found unnamed in the last check (back, forward, up, refresh, new tab, close tab, address bar).
- Keyboard shortcuts become data: each command has a name, Excel-style defaults are bound, and the user can add, change or remove bindings in the settings file. Changes apply when cairn's window gets focus again.
- New selection commands modelled on Excel: select only the current row (Shift+Space), toggle the current row (Ctrl+Space), "add to selection" mode (Shift+F8), "extend" mode (F8), and jump to the first or last item (Ctrl+Up/Down, Ctrl+Home/End).
- F1 shows every current shortcut, with a button that opens the settings file.

## Capabilities

### New Capabilities
- `window-appearance`: how cairn's window looks: backdrop, its own transparency switch, readable contrast, focus visibility, and accessible names.
- `keyboard-shortcuts`: named commands, default bindings, user overrides from the settings file, keyboard selection modes, and the shortcut list.

### Modified Capabilities
<!-- None. add-explorer-core is not archived yet, so openspec/specs/ has no capabilities to modify. Its "Follows Windows appearance" and "Keyboard navigation" requirements stay as they are, and this change builds on them. -->

## Impact

- Code: `src/main.rs`, `src/ui/app.rs` (actions and bindings), `src/ui/tab.rs`, `src/ui/rows.rs` (selection), `src/ui/theme.rs`, `src/shell/appearance.rs`. New: `src/model/settings.rs`, `src/model/keymap.rs`, `src/ui/tokens.rs`.
- Dependencies: `serde` and `serde_json`. serde_json is already in the build as a dependency of a dependency.
- Branch `feat/look-and-shortcuts` is based on `feat/explorer-core` (PR #1) and should merge after it.
