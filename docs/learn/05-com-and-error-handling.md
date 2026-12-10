# Lesson 5: COM, errors and never overwriting

## COM objects and `Drop`

Windows file work goes through COM objects. `IFileOperation` is one (`src/shell/fileop.rs:60`).
A COM object must be released when you are done. In C you do that by hand.
In Rust the `windows` crate does it for you: when the variable goes out of scope, Rust calls `Drop`, and `Drop` releases the object.
So `op` in `run` needs no cleanup line.

The clipboard has the same idea. `Open` in `src/shell/clipboard.rs:92` opens the clipboard and its `Drop` (`src/shell/clipboard.rs:102`) closes it.
Every early `return` and every `?` still closes the clipboard, so another program is never locked out.

COM also wants each thread to say it will use COM first. `init_com` (`src/shell/fileop.rs:40`) does this once per thread.
The window thread is already set up by gpui, so there it does nothing. Test threads are not, so there it matters.

## Turning Windows errors into messages

A Windows call returns a code. The `windows` crate wraps it in `Result`, and `e.message()` gives the sentence Windows itself would show, such as "The process cannot access the file because it is being used by another process."
`finish_op` (`src/ui/tab.rs:205`) puts the action in front of that sentence (`src/ui/tab.rs:221`) and shows it in red above the table.

One trap: with Windows' own error windows turned off, `PerformOperations` still says "ok" when an item failed.
It only sets an "aborted" flag. `run` reads that flag (`src/shell/fileop.rs:79`) and turns it into an error, so a locked file is reported instead of silently skipped.
The flag cannot tell a failure from a Cancel click, so the message names both.

After every operation `finish_op` reads the folder again, so the list always matches the disk, even when the operation only half worked.

## Why cairn never overwrites

- Copy and move with Windows' windows on: Windows asks "replace, skip or keep both" and nothing is touched until you answer.
- Rename: `rename` refuses if the new name exists (`src/shell/fileop.rs:95`), because a rename conflict is not something Windows asks about.
- Tests run with Windows' windows off, because nobody is there to click. Then `FOF_RENAMEONCOLLISION` (`src/shell/fileop.rs:71`) makes Windows pick a new name instead of replacing the old file.
- Undo only removes or moves back what cairn itself created. `free_targets` (`src/shell/fileop.rs:161`) leaves out any name that was already taken, so undo cannot delete your older file.

## Undo

Windows keeps its own undo list, but a program like cairn cannot trigger it. So cairn keeps its own record of the last rename, copy or move (`Undo`, `src/shell/fileop.rs:29`) and reverses it with another operation (`undo`, `src/shell/fileop.rs:129`).
Deleting to the Recycle Bin is not in the record: you restore those from the bin.
