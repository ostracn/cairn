# Lesson 4: unsafe and the Windows API

Rust checks your code so it cannot crash memory. Some jobs, like calling Windows, cannot be checked by the compiler. For those Rust has `unsafe`.

## What `unsafe` means

An `unsafe` block says: "the compiler cannot check this, so I promise it is correct."
It does not turn off all checks. It only allows a few extra things, like calling a Windows function.
Look at `src/shell/open.rs:31`. The call to `ShellExecuteExW` is the only unsafe line in the file.

## Why it is fenced into `src/shell/`

Every promise is a place a bug can hide. So cairn keeps all of them in one folder, `src/shell/`.
The rest of the program calls safe functions like `open` (`src/shell/open.rs:8`) and never sees `unsafe`.
Each block has a one-line `// SAFETY:` comment that says why the promise holds (`src/shell/open.rs:30`).

## Wide strings

Windows does not use Rust's UTF-8 text. It wants UTF-16, a list of 16-bit numbers that ends with a zero.
`src/shell/open.rs:21` builds that list from the path. The zero at the end is added by `.chain(Some(0))`.
The list is kept in a variable until the call is over, because Windows only gets a pointer to it.

## `windows::core::Result`

Windows functions report failure with a code. The `windows` crate turns that into a normal Rust `Result`.
`open` returns `windows::core::Result<()>` (`src/shell/open.rs:8`), so the caller can use the same `match` and `if let Err` it uses for every other error.
`src/ui/tab.rs:161` shows the error to the user instead of crashing.

## Two ways to call the same function

`open` and `properties` (`src/shell/open.rs:14`) both go through `run` (`src/shell/open.rs:19`).
The only difference is the verb. No verb means "do the default thing" (open). The verb `properties` shows the Windows Properties dialog.
