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

The translucent window backdrop needs Windows Settings > Personalization > Colors > Transparency effects turned on.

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
