# cairn

A fast file explorer for Windows, written in Rust with GPUI.

## What it does today

- Browse folders in a details view (name, type, size, modified) that stays smooth in very large folders
- Sort by any column, back / forward / up, address bar, sidebar with drives and known folders
- Tabs, each with its own history
- Select with click, Shift, Ctrl and the keyboard; open files with their default app
- New folder, rename, copy, cut, paste, delete (Recycle Bin or permanent), undo, using the Windows clipboard and dialogs
- Filter the open folder as you type, or search all folders below it by name
- The Windows right-click menu and Properties dialog
- Follows the Windows light or dark mode and accent colour

## Requirements

- Windows 10 or 11
- Rust stable with the MSVC toolchain (`rustup default stable-x86_64-pc-windows-msvc`)
- Visual Studio Build Tools with the "Desktop development with C++" workload


## Settings

cairn reads `%APPDATA%\cairn\settings.json`. Press F1 and choose "Open settings file" to create it with an example. It is read at start-up and again whenever you switch back to cairn.

```json
{
  "transparency": true,
  "shortcuts": {
    "ctrl-d": "delete",
    "f9": null
  }
}
```

- `shortcuts` maps a key to a command name; `null` removes a default. Unmentioned keys keep their defaults. Problems (bad JSON, unknown command, unreadable key) never stop cairn: it keeps what it could read and shows a bar listing them.
- `transparency` (default true) turns the translucent backdrop on or off. With Windows' Transparency effects on, cairn shows the blurred acrylic backdrop. With it off (Settings > Personalization > Colors), cairn still shows a plain see-through backdrop instead of going opaque. Set `transparency` to false for a solid window.

### Default shortcuts

| Command | Keys |
|---|---|
| open / open_in_new_tab | Enter / Ctrl+Enter |
| copy / cut / paste | Ctrl+C, Ctrl+Insert / Ctrl+X / Ctrl+V, Shift+Insert |
| undo | Ctrl+Z |
| rename | F2 |
| delete / delete_permanently | Delete, Ctrl+- / Shift+Delete |
| new_folder | Ctrl+Shift+N, Ctrl+Shift+= |
| select_all / select_one / toggle_selection | Ctrl+A / Shift+Space / Ctrl+Space |
| add_to_selection_mode / extend_mode | Shift+F8 / F8 (Space toggles in add mode; Escape or the same key ends a mode) |
| move_up, move_down, move_home, move_end, page_up, page_down | Up, Down, Home, End, PageUp, PageDown |
| move_first / move_last | Ctrl+Up, Ctrl+Home / Ctrl+Down, Ctrl+End |
| extend_* | the move keys with Shift |
| next_tab / previous_tab | Ctrl+PageDown, Ctrl+Tab / Ctrl+PageUp, Ctrl+Shift+Tab |
| new_tab / close_tab | Ctrl+T, Shift+F11 / Ctrl+W, Ctrl+F4 |
| go_to / find | Ctrl+G, Ctrl+L, Alt+D / Ctrl+F |
| refresh | F5, F9 |
| properties | Alt+Enter, Ctrl+1 |
| context_menu | Shift+F10, Menu key |
| back / forward / up | Alt+Left / Alt+Right / Alt+Up, Backspace |
| cancel | Escape |
| show_shortcuts | F1 (Escape closes the list) |

F1 always shows the current table, with your own keys marked.

## Build and run

```
cargo build --release
cargo run --release
```

The first build compiles about 400 crates and takes several minutes.

## Tests

```
cargo test
cargo clippy --all-targets -- -D warnings
```

Two tests are ignored by default: the clipboard round trip overwrites your real desktop clipboard, and the 100,000-file listing benchmark is slow. Run them on purpose with:

```
cargo test -- --ignored
```

## Learning notes

Short lessons that point at cairn's own code are in [docs/learn/](docs/learn/).

## License

MIT, see [LICENSE](LICENSE).
