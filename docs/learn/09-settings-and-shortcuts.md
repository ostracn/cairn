# 9. Settings and shortcuts

How cairn reads `%APPDATA%\cairn\settings.json` and turns it into key bindings. Rust ideas used: `enum` matching, `Option`, returning problems instead of failing, pure functions.

## Reading JSON with serde_json

cairn does not use serde's derive macros. `serde_json::from_str` (`src/model/settings.rs:75`) turns the text into a `Value`, a tree that can be an object, string, bool or null. Then `parse` walks it with `match`.

- `let Value::Object(map) = value else { ... }` (`src/model/settings.rs:86`) says: the file must be an object, otherwise record a problem and stop.
- A shortcut set to `null` becomes `None` (`src/model/settings.rs:102`). `None` later means "remove this key".

The function returns `(Settings, Vec<String>)`: the settings it could read, and a list of messages. It never fails, so a typo cannot stop cairn from starting. Missing settings fall back to `Default` (`src/model/settings.rs:12`).

## The merge function

`merge` (`src/model/keymap.rs:361`) takes the default table and the user's list and returns the new table plus problems. It is pure: no files, no window. That is why the tests for it are short.

Each key is first cleaned by `canonical_key` (`src/model/keymap.rs:368`) so `Shift-Ctrl-D` and `ctrl-shift-d` are the same key. A command name is looked up with `command` (`src/model/keymap.rs:264`); an unknown name becomes a message and the rest still applies.

## GPUI actions and key contexts

An action is a small named type. `actions!` declares them (`src/ui/app.rs:19`), and a view reacts with `on_action` (for F1: `src/ui/app.rs:505`).

`apply` (`src/ui/keys.rs:42`) turns each merged binding into a GPUI binding:

1. `cx.build_action(name, None)` makes an action from its text name (`src/ui/keys.rs:55`).
2. `KeyBindingContextPredicate::parse` reads a context such as `Tab && !Input` (`src/ui/keys.rs:66`).
3. `KeyBinding::load` joins key, action and context (`src/ui/keys.rs:73`).
4. The whole table is replaced at once (`src/ui/keys.rs:81`, `src/ui/keys.rs:82`).

A key context is a label a view puts on itself. `Explorer` is set at `src/ui/app.rs:489`; the list view sets `Tab`, or `Tab AddMode` while add mode is on (`src/ui/tab.rs:917`). A binding only fires when its context matches the focused view or one of its parents.

Keys that type text (Space, letters) get `&& !Input` added by `context` (`src/model/keymap.rs:337`, `src/model/keymap.rs:353`), so a text box keeps them.

## F1 and the settings file

The F1 list is built by `listing` from the merged table, and marks user keys. "Open settings file" calls `ensure_file` (`src/model/settings.rs:26`), which uses `create_new` (`src/model/settings.rs:32`): it fails with "already exists" if the file is there, which is treated as success, so your file is never overwritten.
