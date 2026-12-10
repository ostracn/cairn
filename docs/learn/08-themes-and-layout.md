# 8. Themes and layout

This lesson shows how cairn gets its Windows 11 look. Rust ideas used: `Option`, small pure functions, closures, traits for builder-style UI.

## Ask Windows, then decide in plain Rust

`src/shell/appearance.rs:14` (`read`) asks the registry two questions: do apps use the light theme, and what is the accent colour. The registry call is `unsafe` (`src/shell/appearance.rs:33`), so it lives in `src/shell/` with the rest.

The decisions are not unsafe. `is_dark` (`src/shell/appearance.rs:21`) turns a number into a bool. Because it is a plain function with an `Option<u32>` in, it is easy to test. A missing value is `None`, and `None` means "Windows default".

## One place sets the colours

`src/ui/theme.rs:15` (`apply`) runs once at start. It picks light or dark, then changes a few theme colours inside one closure. The closure gets `&mut Theme` and edits fields. gpui-kit then redraws everything.

Look at `src/ui/theme.rs:32`: the file list gets a half-see-through layer. The window, title bar, sidebar and tab strip are set fully clear. That is how the Mica backdrop shows through.

## Acrylic

`src/shell/appearance.rs:29` (`apply_backdrop`) asks Windows for the acrylic backdrop after the window opens. `src/main.rs` keeps a non-opaque background so gpui keeps an alpha channel. The clear theme colours then let the blurred desktop show through.

## Layout is a tree of builders

A GPUI view is a tree you build with method calls: `v_flex().child(...).child(...)`. Each method takes `self` and returns it, so calls chain.

- `src/ui/app.rs:161` (`render`) builds the window: a `TitleBar` holding the tabs (`src/ui/app.rs:221`), then the sidebar next to the active tab.
- `src/ui/app.rs:127` (`place_group`) turns a list of `Place` into sidebar items. The item for the folder you are in is marked `active`.
- `src/ui/tab.rs:701` is the "Show hidden items" switch. Its closure runs when you flip it.

## Keyboard

`src/ui/app.rs` binds keys to actions. `src/ui/tab.rs:624` (`mover`) is a generic function: one body serves all twelve arrow, Home, End and Page actions. `src/ui/rows.rs:154` (`move_cursor`) does the real work on plain data, so tests need no window.

`src/ui/app.rs:103` (`show`) gives the file list the keyboard whenever a tab is shown.

## Cut and paste

`src/shell/clipboard.rs:119` (`clear`) empties the clipboard. After a cut is pasted, cairn calls it, as Explorer does.

## Try it

Change the `0.65` in `src/ui/theme.rs` and run `cargo run`. You will see the file list get more or less see-through.

## Icons

The kit only bundles a small icon set. `src/ui/assets.rs:6` adds the six place icons. A missing icon draws nothing, so a test loads every icon cairn uses.
