# Lesson 1: Cargo and crates

## Cargo

Cargo is Rust's build tool. It downloads libraries, compiles your code, and runs it.
You use it through commands: `cargo build` compiles, `cargo run` compiles and starts the program.

## A crate

A crate is one unit of Rust code. cairn is a crate. The libraries cairn uses are crates too.
Crates come from crates.io, the public shelf of Rust libraries.

## Cargo.toml

`Cargo.toml` is cairn's recipe card. It is the file at the repo root.

- `Cargo.toml:1` starts the `[package]` section, which says who cairn is.
- `Cargo.toml:4` sets `edition = "2024"`. An edition is a version of the Rust language rules.
- `Cargo.toml:6` starts `[dependencies]`. These are the crates cairn needs.
- `Cargo.toml:7` asks for `gpui-kit`, the toolkit that draws cairn's window.
- `Cargo.toml:8` asks for `windows`, Microsoft's crate for calling Windows.

## Version pins

Line 7 says `"=0.13.0"`. The `=` means exactly that version and no other.
Without the `=`, Cargo may take newer compatible versions.
We pin because these crates are young and often break between versions.
We upgrade on purpose, in a change of its own.

Line 8 also lists `features`. A feature is an optional part of a crate.
We turn on only the parts of the Windows API that cairn will call, so the build stays small.

## Cargo.lock

Cargo writes `Cargo.lock` the first time it builds. It records the exact version of every crate, including the ones your crates use.
That makes every build on every machine use the same code.

## The first program

`src/main.rs` is where the program starts. `fn main` at `src/main.rs:11` is the entry point.
It starts the app and opens one empty window titled "cairn".
`src/main.rs:3` defines `Empty`, the view that fills the window, and `src/main.rs:5` says how to draw it.

## The target folder

Cargo puts build output in `target/`. It is big and can be rebuilt, so `.gitignore:1` keeps it out of git.
