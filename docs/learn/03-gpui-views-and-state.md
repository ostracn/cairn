# Lesson 3: Views, state and background work

cairn draws its window with gpui-kit. This lesson covers the few ideas the UI code uses.

## A view is a struct plus a render function

A view is an ordinary struct that holds its own state. It also has a `render` function that turns that state into elements on screen.
Look at `Tab` in `src/ui/tab.rs:24`. It holds the folder history, the address box and the table.
Its `render` function is at `src/ui/tab.rs:168`.

## Entities: shared handles to views

You never hold a view directly. You hold an `Entity<Tab>`, a handle that GPUI owns.
`Explorer` keeps one handle per tab (`src/ui/app.rs:20`).
To change a tab you call `update`, which gives you `&mut Tab` for a moment. See `src/ui/app.rs:82`.

## `cx.notify()`: "I changed, draw me again"

GPUI only redraws a view when told its state changed.
After `finish` swaps in a new listing it ends with `cx.notify()` (`src/ui/tab.rs:158`).
Forget that line and the data changes but the screen does not.

## Background tasks keep the window responsive

Reading a big folder can take a while. If it ran on the UI thread, the window would freeze.
`load` (`src/ui/tab.rs:123`) starts the read on a background thread with `background_spawn` (`src/ui/tab.rs:126`).
When the read ends, the result comes back to the tab and `finish` (`src/ui/tab.rs:131`) uses it.

The task is stored in the field `load_task` (`src/ui/tab.rs:31`).
Putting a new task there drops the old one, and a dropped task is cancelled. So only the newest folder read can finish.

## Closures and `move`

A closure is a small unnamed function, like `|tab, _, window, cx| tab.back(window, cx)`.
When a closure must outlive the function that made it, `move` hands it its own copy of the values it uses.
The header click in `src/ui/rows.rs:121` uses `move` so the closure keeps its own copy of `key`.
`cx.listener` turns such a closure into a click handler that can reach the view's state.
