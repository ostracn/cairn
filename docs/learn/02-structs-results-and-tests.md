# Lesson 2: Structs, results and tests

## Structs and enums

A struct groups named fields. `Entry` at `src/model/entry.rs:10` holds what cairn knows about one file or folder.
An enum is a choice of one among a few. `Kind` at `src/model/entry.rs:4` is either `Folder` or `File`.
`NameError` at `src/model/names.rs:4` is an enum too. Each choice names one reason a file name is bad.

## Result and the question mark

Reading a folder can fail. Rust does not hide that. The function says so in its type.
`read_folder` at `src/model/listing.rs:12` returns `io::Result<Vec<Entry>>`: either the list, or an error.
`validate` at `src/model/names.rs:24` returns `Result<(), NameError>`. `Ok(())` means the name is fine.

The `?` at the end of `fs::read_dir(path)?` (`src/model/listing.rs:14`) means: if this failed, return the error now. Otherwise carry on with the value.
Line 15 skips one bad entry instead, with `let ... else { continue }`.

## Ownership of Vec<Entry>

`read_folder` builds a `Vec<Entry>` and hands it to the caller. The caller now owns it. Nobody else can change it at the same time.
That is why cairn needs no locks for the listing: one owner at a time.

Moving a value out of a place that must stay filled needs `std::mem::replace`. See `src/model/history.rs:28`.
It puts the new path in `current` and gives back the old one, so history can save it.

## Tests

A function marked `#[test]` runs when you type `cargo test`. It passes unless it panics.
`assert_eq!` panics when two values differ. Examples start at `src/model/history.rs:61` and `src/model/names.rs:67`.
Tests sit in a `mod tests` at the bottom of the same file, so they can use the code above them.
The slow 100,000-file test in `src/model/listing.rs` is marked `#[ignore]`. Run it on purpose with `cargo test -- --ignored`.
