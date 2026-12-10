# Lesson 6: threads, channels and atomics

## Why search runs on another thread

A search can read hundreds of thousands of folders. If the window thread did it, the window would freeze.
So the walk runs on a background thread: `cx.background_spawn` in `src/ui/tab.rs:356`.
The window thread keeps drawing and handling clicks.

## Channels: how the walk reports back

Two threads should not poke at the same `Vec`. Instead the walk **sends** each hit down a channel and the window thread **receives** it.
`mpsc::channel()` (`src/ui/tab.rs:349`) makes a pair: `tx` (sender) and `rx` (receiver). "mpsc" means many senders, one receiver.
The walk takes only the sender: `tx: &Sender<Found>` in `src/model/search.rs:20`.
What it sends is a `Found`, an enum (`src/model/search.rs:11`): either one `Hit`, or `Done` when it has finished.

`send` fails when the receiver is gone. The walk treats that as "nobody wants this any more" and stops.

## Pulling in batches

The window thread does not wake for every hit. A loop asks every 50 ms (`PULL_EVERY`, `src/ui/tab.rs:30`) and calls `try_recv` (`src/ui/tab.rs:361`), which returns at once when nothing is waiting.
It takes at most 500 hits per round, then updates the table once. That keeps the table cheap even when a search matches thousands of names.

## Atomics: a flag both threads can see

To cancel, the window thread must tell the walk to stop. A plain `bool` cannot be shared safely between threads.
An `AtomicBool` can: reading and writing it is one indivisible step.
`Arc` (atomic reference count) lets both threads own the same flag; it is freed when the last owner drops it (`src/ui/tab.rs:36`).
The UI writes it with `store(true, ...)` (`src/ui/tab.rs:332`). The walk checks it with `load` before each folder and each entry (`src/model/search.rs:25` and `src/model/search.rs:33`).
`Ordering::Relaxed` means "no ordering promises with other memory". That is enough here because the flag carries no data, only "stop".

## Cancelling by dropping

`Search` in `src/ui/tab.rs:34` implements `Drop` (`src/ui/tab.rs:43`): when a `Search` value goes away, it sets the flag.
So a new search, leaving the folder, or closing the tab all stop the old walk without any extra code at those places.

## `Send`

Rust only lets a value cross to another thread if its type is `Send`. The sender, the `Arc<AtomicBool>`, the path and the query text all are.
That is why the compiler is happy with the `async move` block at `src/ui/tab.rs:356`: it moves those values into the thread, and cairn cannot use them there afterwards by accident.

## Tests

Tests never search a real drive. They build a temp folder tree, including a junction made with `mklink /J`, and read the channel after the walk ends (`run` in `src/model/search.rs:61`).
