use crate::model::entry::Entry;
use crate::model::history::History;
use crate::model::listing::read_folder;
use crate::model::names::{next_new_folder_name, validate};
use crate::model::search::{Found, search};
use crate::shell::clipboard::{self, Effect};
use crate::shell::fileop::{self, Delete, Ui};
use crate::shell::menu;
use crate::shell::open;
use crate::ui::app::{
    AddMode, CancelPrompt, ContextMenu, CopySelected, CutSelected, DeletePermanently,
    DeleteSelected, ExtendDown, ExtendEnd, ExtendFirst, ExtendHome, ExtendLast, ExtendMode,
    ExtendPageDown, ExtendPageUp, ExtendUp, Find, GoBack, GoForward, GoTo, GoUp, MoveDown, MoveEnd,
    MoveFirst, MoveHome, MoveLast, MovePageDown, MovePageUp, MoveUp, NewFolder, OpenSelected,
    Paste, Properties, RenameSelected, SelectAll, SelectOne, ToggleInMode, ToggleSelection, Undo,
};
use crate::ui::rows::{FolderRows, Mode, PAGE, Step};
use crate::ui::status::status_text;
use crate::ui::tokens;
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState},
    switch::Switch,
    table::{DataTable, TableEvent, TableState},
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;
use windows::Win32::Foundation::HWND;

// The walk runs flat out on a background thread; the UI takes what it has found this often,
// in chunks, so a search that matches thousands of names cannot flood the table.
const PULL_EVERY: Duration = Duration::from_millis(50);
const PULL_AT_MOST: usize = 500;

/// One recursive search. Dropping it (new search, leaving the folder, closing the tab) cancels the walk.
struct Search {
    query: String,
    cancel: Arc<AtomicBool>,
    running: bool,
    found: usize,
    skipped: usize,
    _pull: Task<()>,
}

impl Drop for Search {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// How a finished folder read moves the history. Moves wait for the read to succeed.
#[derive(Clone, Copy)]
enum Nav {
    Visit,
    Back,
    Forward,
    Up,
    Refresh,
}

/// A question shown above the table that must be answered before anything else happens.
enum Prompt {
    Rename {
        old: String,
        input: Entity<InputState>,
        _enter: Subscription,
    },
    ConfirmDelete(Vec<Entry>),
}

pub struct Tab {
    history: History,
    address: Entity<InputState>,
    filter: Entity<InputState>,
    search: Option<Search>,
    table: Entity<TableState<FolderRows>>,
    show_hidden: bool,
    error: Option<String>,
    // Kept apart from `error` because a refresh clears `error` but must not hide a failed operation.
    notice: Option<String>,
    prompt: Option<Prompt>,
    last_undo: Option<fileop::Undo>,
    select_after_load: Vec<String>,
    ui: Ui,
    // What undoing a copy does with the copy; tests switch it so they never touch the Recycle Bin.
    undo_delete: Delete,
    // Replacing the task drops the old one, so only the newest read can finish.
    load_task: Task<()>,
    _enter: Subscription,
    _filter_events: Subscription,
    _row_events: Subscription,
    focus: FocusHandle,
}

impl Tab {
    pub fn new(start: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Tab {
        let address = cx.new(|cx| InputState::new(window, cx));
        let table = cx.new(|cx| {
            TableState::new(FolderRows::new(), window, cx)
                .sortable(false)
                .col_selectable(false)
                .row_selectable(false)
                .col_resizable(false)
        });
        let row_events = cx.subscribe_in(
            &table,
            window,
            |tab, _, event: &TableEvent, window, cx| match event {
                TableEvent::DoubleClickedRow(row) => tab.open_row(*row, window, cx),
                TableEvent::RightClickedRow(row) => tab.show_menu(*row, None, window, cx),
                _ => {}
            },
        );
        let enter = cx.subscribe_in(
            &address,
            window,
            |tab, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    tab.go_typed(window, cx);
                }
            },
        );
        let filter = cx
            .new(|cx| InputState::new(window, cx).placeholder("Filter, Enter searches subfolders"));
        let filter_events = cx.subscribe_in(
            &filter,
            window,
            |tab, filter, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    let text = filter.read(cx).value();
                    tab.table.update(cx, |table, cx| {
                        table.delegate_mut().set_filter(&text);
                        table.refresh(cx);
                    });
                }
                InputEvent::PressEnter { .. } => tab.start_search(window, cx),
                _ => {}
            },
        );
        let mut tab = Tab {
            history: History::new(start.clone()),
            address,
            filter,
            search: None,
            table,
            show_hidden: false,
            error: None,
            notice: None,
            prompt: None,
            last_undo: None,
            select_after_load: Vec::new(),
            ui: Ui::Show,
            undo_delete: Delete::RecycleBin,
            load_task: Task::ready(()),
            _enter: enter,
            _filter_events: filter_events,
            _row_events: row_events,
            focus: cx.focus_handle(),
        };
        tab.load(start, Nav::Refresh, window, cx);
        tab
    }

    /// Gives the file list the keyboard, so the arrow keys and shortcuts work without a click.
    pub fn focus_list(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
    }

    pub fn current(&self) -> &Path {
        self.history.current()
    }

    #[cfg(test)]
    pub fn can_back(&self) -> bool {
        self.history.can_back()
    }

    pub fn title(&self) -> String {
        let path = self.history.current();
        match path.file_name() {
            Some(name) => name.to_string_lossy().into_owned(),
            None => path.display().to_string(),
        }
    }

    #[cfg(test)]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn open(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.load(path, Nav::Visit, window, cx);
    }

    pub fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = self.history.back_target().map(Path::to_path_buf) {
            self.load(path, Nav::Back, window, cx);
        }
    }

    pub fn forward(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = self.history.forward_target().map(Path::to_path_buf) {
            self.load(path, Nav::Forward, window, cx);
        }
    }

    pub fn up(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = self.history.up_target().map(Path::to_path_buf) {
            self.load(path, Nav::Up, window, cx);
        }
    }

    pub fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.load(
            self.history.current().to_path_buf(),
            Nav::Refresh,
            window,
            cx,
        );
    }

    pub fn toggle_hidden(&mut self, cx: &mut Context<Self>) {
        self.show_hidden = !self.show_hidden;
        let show = self.show_hidden;
        self.table.update(cx, |table, cx| {
            table.delegate_mut().set_show_hidden(show);
            table.refresh(cx);
        });
        cx.notify();
    }

    /// The selected entries, in table order, for the file operations to act on.
    pub fn selected_entries(&self, cx: &gpui_kit::App) -> Vec<Entry> {
        self.table.read(cx).delegate().selected_entries()
    }

    /// Arrow, Home, End and Page keys: move the cursor row (Shift: extend the selection) and keep it in view.
    pub fn move_selection(&mut self, step: Step, extend: bool, cx: &mut Context<Self>) {
        self.table.update(cx, |table, cx| {
            let Some(row) = table.delegate_mut().move_cursor(step, extend) else {
                return;
            };
            let visible = table.visible_range().rows().clone();
            if row < visible.start {
                table.scroll_to_row(row, cx);
            } else if row >= visible.end {
                // Put the row at the bottom edge rather than the top, as a list does when going down.
                table.scroll_to_row((row + 2).saturating_sub(visible.len()), cx);
            }
            cx.notify();
        });
    }

    /// Runs a change on the rows, then redraws.
    fn edit_rows(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut FolderRows)) {
        self.table.update(cx, |table, cx| {
            change(table.delegate_mut());
            cx.notify();
        });
        cx.notify();
    }

    /// The one selected folder, if the selection is exactly that.
    pub fn selected_folder(&self, cx: &gpui_kit::App) -> Option<PathBuf> {
        match self.selected_entries(cx).as_slice() {
            [only] if only.is_folder() => Some(self.path_of(&only.name)),
            _ => None,
        }
    }

    /// The label for the status bar while a keyboard selection mode is on.
    pub fn mode_label(&self, cx: &gpui_kit::App) -> Option<&'static str> {
        self.table.read(cx).delegate().mode_label()
    }

    /// Gives a text box the keyboard with all its text selected, so typing replaces it.
    fn focus_and_select_all(
        input: &Entity<InputState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let handle = input.read(cx).focus_handle(cx);
        handle.focus(window, cx);
        window.dispatch_action(Box::new(gpui_kit::component::input::SelectAll), cx);
    }

    /// Ctrl+L: the address box takes the keyboard.
    pub fn go_to(&self, window: &mut Window, cx: &mut Context<Self>) {
        Self::focus_and_select_all(&self.address, window, cx);
    }

    /// Ctrl+F: the filter box takes the keyboard.
    pub fn find(&self, window: &mut Window, cx: &mut Context<Self>) {
        Self::focus_and_select_all(&self.filter, window, cx);
    }

    /// Shift+F10: the Windows menu for the cursor row, or for the folder with no cursor,
    /// opened at that row instead of at the mouse pointer.
    pub fn context_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let row = self.table.read(cx).delegate().cursor_row();
        let at = self.menu_anchor(row, window, cx);
        self.show_menu(row, at, window, cx);
    }

    /// Where a keyboard-opened menu goes, in window pixels: just inside the row's left edge and
    /// half way down it, kept inside the visible list. None until the list has been laid out.
    fn menu_anchor(
        &self,
        row: Option<usize>,
        window: &Window,
        cx: &gpui_kit::App,
    ) -> Option<(i32, i32)> {
        let handle = self.table.read(cx).vertical_scroll_handle.0.borrow();
        let list = handle.base_handle.bounds();
        let item = handle.last_item_size?.item.height;
        let top = list.origin.y + handle.base_handle.offset().y + item * row.unwrap_or(0) as f32;
        let y = (top + item / 2.0).clamp(list.top(), list.bottom());
        let x = list.origin.x + tokens::SP_12 * 2.0;
        let scale = window.scale_factor();
        Some(((f32::from(x) * scale) as i32, (f32::from(y) * scale) as i32))
    }

    pub fn select_all(&mut self, cx: &mut Context<Self>) {
        self.table.update(cx, |table, cx| {
            table.delegate_mut().select_all();
            cx.notify();
        });
    }

    fn open_row(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        let entry = self.table.read(cx).delegate().entry(row).cloned();
        if let Some(entry) = entry {
            self.open_entries(vec![entry], window, cx);
        }
    }

    /// Enter: one folder opens in this tab; otherwise every selected file opens.
    pub fn open_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let entries = self.selected_entries(cx);
        self.open_entries(entries, window, cx);
    }

    fn open_entries(&mut self, entries: Vec<Entry>, window: &mut Window, cx: &mut Context<Self>) {
        if let [only] = entries.as_slice()
            && only.is_folder()
        {
            self.open(self.history.current().join(&only.name), window, cx);
            return;
        }
        for entry in entries.iter().filter(|e| !e.is_folder()) {
            let path = self.history.current().join(&entry.name);
            if let Err(e) = open::open(&path) {
                self.error = Some(format!("Cannot open {}: {e}", path.display()));
                cx.notify();
            }
        }
    }

    /// Alt+Enter: the Windows Properties window for the selected item, or for this folder.
    pub fn properties(&mut self, cx: &mut Context<Self>) {
        let target = self
            .selected_paths(cx)
            .into_iter()
            .next()
            .unwrap_or_else(|| self.history.current().to_path_buf());
        if let Err(e) = open::properties(&target) {
            self.notice = Some(format!("Cannot show properties: {}", e.message()));
            cx.notify();
        }
    }

    /// Right-click: the Windows menu for the item under the mouse (selecting it first, as Explorer
    /// does), or for the folder when the click is not on a row.
    /// `at` is a window position in pixels; None means the mouse pointer.
    fn show_menu(
        &mut self,
        row: Option<usize>,
        at: Option<(i32, i32)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(row) = row {
            let entry = self.table.read(cx).delegate().entry(row).cloned();
            if let Some(entry) = entry
                && !self
                    .selected_entries(cx)
                    .iter()
                    .any(|e| e.name == entry.name)
            {
                self.table.update(cx, |table, cx| {
                    table.delegate_mut().click_row(row, false, false);
                    cx.notify();
                });
            }
        }
        let items = if row.is_some() {
            self.selected_paths(cx)
        } else {
            Vec::new()
        };
        let Ok(RawWindowHandle::Win32(handle)) = window.window_handle().map(|h| h.as_raw()) else {
            return;
        };
        let hwnd = HWND(handle.hwnd.get() as *mut _);
        let folder = self.history.current().to_path_buf();
        // The menu runs its own message loop, so it must start after this mouse event is finished.
        cx.defer_in(window, move |tab, window, cx| {
            match menu::show(
                hwnd,
                &menu::Target {
                    folder: &folder,
                    items: &items,
                },
                at,
            ) {
                // A command may have changed the folder, so read it again.
                Ok(true) => tab.refresh(window, cx),
                Ok(false) => {}
                Err(e) => {
                    tab.notice = Some(format!("Cannot show the menu: {}", e.message()));
                    cx.notify();
                }
            }
        });
    }

    fn path_of(&self, name: &str) -> PathBuf {
        self.history.current().join(name)
    }

    #[cfg(test)]
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    /// Shows the outcome of an operation, remembers how to undo it, and re-reads the folder so the
    /// listing matches the disk even when the operation failed half way.
    fn finish_op<T>(
        &mut self,
        what: &str,
        result: windows::core::Result<T>,
        undo: impl FnOnce(T) -> Option<fileop::Undo>,
        select: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(value) => {
                self.notice = None;
                if let Some(record) = undo(value) {
                    self.last_undo = Some(record);
                }
            }
            Err(e) => self.notice = Some(format!("{what}: {}", e.message())),
        }
        self.select_after_load = select;
        self.refresh(window, cx);
    }

    pub fn new_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let existing = self.table.read(cx).delegate().all_names();
        let name = next_new_folder_name(&existing);
        let result = fileop::new_folder(self.history.current(), &name, self.ui);
        let made = result.is_ok();
        self.finish_op(
            "Cannot create a folder",
            result,
            |_| None,
            vec![name.clone()],
            window,
            cx,
        );
        if made {
            self.start_rename_of(name, window, cx);
        }
    }

    pub fn rename_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let [only] = self.selected_entries(cx).as_slice() {
            self.start_rename_of(only.name.clone(), window, cx);
        }
    }

    fn start_rename_of(&mut self, old: String, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| InputState::new(window, cx));
        input.update(cx, |input, cx| {
            input.set_value(old.clone(), window, cx);
            input.select_all(window, cx);
            input.focus(window, cx);
        });
        let enter = cx.subscribe_in(&input, window, |tab, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                tab.commit_rename(window, cx);
            }
        });
        self.prompt = Some(Prompt::Rename {
            old,
            input,
            _enter: enter,
        });
        cx.notify();
    }

    pub fn commit_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Prompt::Rename { old, input, .. }) = &self.prompt else {
            return;
        };
        let (old, new) = (old.clone(), input.read(cx).value().to_string());
        if new == old {
            self.close_prompt(window, cx);
        } else if let Err(e) = validate(&new) {
            // The prompt stays open so the user can fix the name.
            self.notice = Some(e.to_string());
        } else {
            self.close_prompt(window, cx);
            let result = fileop::rename(&self.path_of(&old), &new, self.ui);
            self.finish_op(
                &format!("Cannot rename {old}"),
                result,
                Some,
                vec![new],
                window,
                cx,
            );
        }
        cx.notify();
    }

    // The prompt's input had the keyboard; give it back so shortcuts keep working.
    fn close_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.prompt = None;
        self.focus.focus(window, cx);
    }

    /// Escape: closes a question, else stops a running search, else leaves the search results.
    pub fn cancel_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.prompt.is_none() && self.table.update(cx, |t, _| t.delegate_mut().end_mode()) {
            // A selection mode ends first; the next Escape does the rest.
        } else if self.prompt.is_none()
            && let Some(search) = &self.search
        {
            if search.running {
                search.cancel.store(true, Ordering::Relaxed);
            } else {
                self.end_search(cx);
            }
        } else {
            self.close_prompt(window, cx);
        }
        cx.notify();
    }

    pub fn start_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let query = self.filter.read(cx).value().trim().to_string();
        if query.is_empty() {
            return;
        }
        let root = self.history.current().to_path_buf();
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        let (flag, text) = (cancel.clone(), query.clone());
        self.table.update(cx, |table, cx| {
            table.delegate_mut().start_search();
            table.refresh(cx);
        });
        let pull = cx.spawn_in(window, async move |this, cx| {
            let walk = cx.background_spawn(async move { search(&root, &text, &flag, &tx) });
            loop {
                cx.background_executor().timer(PULL_EVERY).await;
                let (mut hits, mut done) = (Vec::new(), None);
                while hits.len() < PULL_AT_MOST {
                    match rx.try_recv() {
                        Ok(Found::Hit(entry)) => hits.push(entry),
                        Ok(Found::Done { skipped }) => {
                            done = Some(skipped);
                            break;
                        }
                        Err(_) => break,
                    }
                }
                let finished = done.is_some();
                if this
                    .update(cx, |tab, cx| tab.take_results(hits, done, cx))
                    .is_err()
                    || finished
                {
                    break;
                }
            }
            walk.await;
        });
        // Replacing the old search drops it, which cancels its walk.
        self.search = Some(Search {
            query,
            cancel,
            running: true,
            found: 0,
            skipped: 0,
            _pull: pull,
        });
        cx.notify();
    }

    fn take_results(&mut self, hits: Vec<Entry>, done: Option<usize>, cx: &mut Context<Self>) {
        let Some(search) = &mut self.search else {
            return;
        };
        search.found += hits.len();
        if let Some(skipped) = done {
            search.running = false;
            search.skipped = skipped;
        }
        self.table.update(cx, |table, cx| {
            table.delegate_mut().add_results(hits);
            table.refresh(cx);
        });
        cx.notify();
    }

    fn end_search(&mut self, cx: &mut Context<Self>) {
        self.search = None;
        self.table.update(cx, |table, cx| {
            table.delegate_mut().end_search();
            table.refresh(cx);
        });
    }

    fn search_summary(search: &Search) -> String {
        let skipped = match search.skipped {
            0 => String::new(),
            1 => ", 1 folder could not be read".into(),
            n => format!(", {n} folders could not be read"),
        };
        if search.running {
            format!(
                "Searching for \"{}\": {} found so far",
                search.query, search.found
            )
        } else {
            format!("{} for \"{}\"{skipped}", search.found, search.query)
        }
    }

    pub fn delete_selected(
        &mut self,
        permanent: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let entries = self.selected_entries(cx);
        if entries.is_empty() {
            return;
        }
        if permanent {
            self.prompt = Some(Prompt::ConfirmDelete(entries));
            cx.notify();
        } else {
            self.delete_entries(&entries, Delete::RecycleBin, window, cx);
        }
    }

    fn delete_entries(
        &mut self,
        entries: &[Entry],
        how: Delete,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let paths: Vec<PathBuf> = entries.iter().map(|e| self.path_of(&e.name)).collect();
        let result = fileop::delete(&paths, how, self.ui);
        self.finish_op("Cannot delete", result, |_| None, Vec::new(), window, cx);
    }

    fn confirm_delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Prompt::ConfirmDelete(entries)) = self.prompt.take() {
            self.focus.focus(window, cx);
            self.delete_entries(&entries, Delete::Permanent, window, cx);
        }
        cx.notify();
    }

    fn selected_paths(&self, cx: &gpui_kit::App) -> Vec<PathBuf> {
        self.selected_entries(cx)
            .iter()
            .map(|e| self.path_of(&e.name))
            .collect()
    }

    pub fn copy_selected(&mut self, effect: Effect, cx: &mut Context<Self>) {
        let paths = self.selected_paths(cx);
        if paths.is_empty() {
            return;
        }
        self.notice = clipboard::write(&paths, effect)
            .err()
            .map(|e| format!("Cannot use the clipboard: {}", e.message()));
        cx.notify();
    }

    pub fn paste(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (items, effect) = clipboard::read();
        // Explorer empties the clipboard after a cut is pasted, so pasting again does nothing.
        if self.paste_items(&items, effect, window, cx) && effect == Effect::Move {
            let _ = clipboard::clear();
        }
    }

    /// Returns whether the paste worked, so a failed cut keeps its clipboard.
    fn paste_items(
        &mut self,
        items: &[PathBuf],
        effect: Effect,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if items.is_empty() {
            return false;
        }
        let dest = self.history.current().to_path_buf();
        let names: Vec<String> = items
            .iter()
            .filter_map(|p| Some(p.file_name()?.to_string_lossy().into_owned()))
            .collect();
        let (what, result) = match effect {
            Effect::Copy => ("Cannot copy", fileop::copy(items, &dest, self.ui)),
            Effect::Move => ("Cannot move", fileop::move_to(items, &dest, self.ui)),
        };
        let worked = result.is_ok();
        self.finish_op(what, result, |record| record, names, window, cx);
        worked
    }

    pub fn undo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(record) = self.last_undo.take() else {
            return;
        };
        let result = fileop::undo(&record, self.undo_delete, self.ui);
        self.finish_op("Cannot undo", result, |_| None, Vec::new(), window, cx);
    }

    pub fn go_typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.address.read(cx).value();
        let path = PathBuf::from(text.trim().trim_matches('"'));
        self.open(path, window, cx);
    }

    fn load(&mut self, target: PathBuf, nav: Nav, window: &mut Window, cx: &mut Context<Self>) {
        let path = target.clone();
        self.load_task = cx.spawn_in(window, async move |this, cx| {
            let result = cx.background_spawn(async move { read_folder(&path) }).await;
            this.update_in(cx, |tab, window, cx| {
                tab.finish(target, nav, result, window, cx)
            })
            .ok();
        });
    }

    fn finish(
        &mut self,
        target: PathBuf,
        nav: Nav,
        result: io::Result<Vec<Entry>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match result {
            Err(e) => {
                let message = format!("Cannot open {}: {e}", target.display());
                // With nothing on screen to keep (first load, or a folder that went away), say it in the list.
                let blank = matches!(nav, Nav::Refresh);
                self.table.update(cx, |table, cx| {
                    if blank {
                        table.delegate_mut().set_entries(Vec::new());
                        table.delegate_mut().set_unreadable(Some(message.clone()));
                        table.refresh(cx);
                    }
                });
                self.error = Some(message);
            }
            Ok(entries) => {
                match nav {
                    Nav::Visit => self.history.visit(target.clone()),
                    Nav::Back => drop(self.history.back()),
                    Nav::Forward => drop(self.history.forward()),
                    Nav::Up => drop(self.history.up()),
                    Nav::Refresh => {}
                }
                self.error = None;
                // Any finished read ends a search: its results belong to the folder it started in.
                self.search = None;
                if !matches!(nav, Nav::Refresh) {
                    self.filter
                        .update(cx, |input, cx| input.set_value("", window, cx));
                    // A refresh keeps focus where it is, e.g. in a rename box that just opened.
                    self.focus.focus(window, cx);
                }
                let select = std::mem::take(&mut self.select_after_load);
                self.table.update(cx, |table, cx| {
                    if !matches!(nav, Nav::Refresh) {
                        table.delegate_mut().clear_selection();
                    }
                    table.delegate_mut().end_search();
                    if !matches!(nav, Nav::Refresh) {
                        table.delegate_mut().set_filter("");
                    }
                    table.delegate_mut().set_entries(entries);
                    if !select.is_empty() {
                        table.delegate_mut().select_names(&select);
                    }
                    table.refresh(cx);
                });
                let text = target.display().to_string();
                self.address
                    .update(cx, |input, cx| input.set_value(text, window, cx));
            }
        }
        cx.notify();
    }

    #[cfg(test)]
    pub fn shown_names(&self, cx: &gpui_kit::App) -> Vec<String> {
        self.table
            .read(cx)
            .delegate()
            .names()
            .into_iter()
            .map(String::from)
            .collect()
    }
}

fn mover<A: Action>(
    step: Step,
    extend: bool,
    cx: &mut Context<Tab>,
) -> impl Fn(&A, &mut Window, &mut App) + 'static {
    cx.listener(move |tab, _: &A, _, cx| tab.move_selection(step, extend, cx))
}

/// An input drawn as one 32px field: soft fill, 4px radius, a 1px bottom stroke that becomes the accent ring on focus.
fn field(input: &Entity<InputState>, name: &'static str, window: &Window, cx: &App) -> Div {
    let theme = cx.theme();
    let focused = input.read(cx).focus_handle(cx).is_focused(window);
    div()
        .h(tokens::CONTROL_HEIGHT)
        .flex()
        .items_center()
        .px(tokens::SP_8)
        .rounded(tokens::RADIUS_CONTROL)
        .bg(theme.list_hover)
        .border_b_1()
        .border_color(theme.border)
        .when(focused, |d| d.border_2().border_color(theme.ring))
        .child(
            Input::new(input)
                .aria_label(name)
                .appearance(false)
                .bordered(false)
                .focus_bordered(false),
        )
}

impl Tab {
    fn status_line(&self, cx: &App) -> String {
        let rows = self.table.read(cx).delegate();
        let selected = rows.selected_entries();
        status_text(
            rows.count(),
            selected.len(),
            selected.iter().map(|e| e.size).sum(),
            self.mode_label(cx),
        )
    }

    fn status_bar(&self, cx: &App) -> impl IntoElement {
        let text = self.status_line(cx);
        h_flex()
            .id("status-bar")
            .role(Role::Status)
            .aria_label(text.clone())
            .h(tokens::STATUS_HEIGHT)
            .flex_shrink_0()
            .items_center()
            .px(tokens::SP_12)
            .text_size(tokens::TEXT_CAPTION)
            .text_color(cx.theme().muted_foreground)
            .bg(cx.theme().table)
            .child(text)
    }
}

impl Render for Tab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size().width;
        self.table.update(cx, |table, cx| {
            if table.delegate_mut().fit(viewport) {
                table.refresh(cx);
            }
        });
        let list_ring = self.focus.is_focused(window) && window.last_input_was_keyboard();
        let ring = cx.theme().ring;
        let history = &self.history;
        v_flex()
            .size_full()
            .track_focus(&self.focus)
            .key_context(if self.table.read(cx).delegate().mode() == Mode::Add {
                "Tab AddMode"
            } else {
                "Tab"
            })
            .on_action(
                cx.listener(|tab, _: &OpenSelected, window, cx| tab.open_selected(window, cx)),
            )
            .on_action(cx.listener(|tab, _: &SelectAll, _, cx| tab.select_all(cx)))
            .on_action(cx.listener(|tab, _: &NewFolder, window, cx| tab.new_folder(window, cx)))
            .on_action(
                cx.listener(|tab, _: &RenameSelected, window, cx| tab.rename_selected(window, cx)),
            )
            .on_action(cx.listener(|tab, _: &DeleteSelected, window, cx| {
                tab.delete_selected(false, window, cx)
            }))
            .on_action(cx.listener(|tab, _: &DeletePermanently, window, cx| {
                tab.delete_selected(true, window, cx)
            }))
            .on_action(
                cx.listener(|tab, _: &CopySelected, _, cx| tab.copy_selected(Effect::Copy, cx)),
            )
            .on_action(
                cx.listener(|tab, _: &CutSelected, _, cx| tab.copy_selected(Effect::Move, cx)),
            )
            .on_action(cx.listener(|tab, _: &Paste, window, cx| tab.paste(window, cx)))
            .on_action(cx.listener(|tab, _: &Properties, _, cx| tab.properties(cx)))
            .on_action(cx.listener(|tab, _: &Undo, window, cx| tab.undo(window, cx)))
            .on_action(
                cx.listener(|tab, _: &CancelPrompt, window, cx| tab.cancel_prompt(window, cx)),
            )
            .on_action(cx.listener(|tab, _: &GoUp, window, cx| tab.up(window, cx)))
            .on_action(cx.listener(|tab, _: &GoBack, window, cx| tab.back(window, cx)))
            .on_action(cx.listener(|tab, _: &GoForward, window, cx| tab.forward(window, cx)))
            .on_action(cx.listener(|tab, _: &GoTo, window, cx| tab.go_to(window, cx)))
            .on_action(cx.listener(|tab, _: &Find, window, cx| tab.find(window, cx)))
            .on_action(cx.listener(|tab, _: &ContextMenu, window, cx| tab.context_menu(window, cx)))
            .on_action(
                cx.listener(|tab, _: &SelectOne, _, cx| tab.edit_rows(cx, |r| r.select_one())),
            )
            .on_action(cx.listener(|tab, _: &ToggleSelection, _, cx| {
                tab.edit_rows(cx, |r| r.toggle_selection())
            }))
            .on_action(cx.listener(|tab, _: &ToggleInMode, _, cx| {
                tab.edit_rows(cx, |r| r.toggle_selection())
            }))
            .on_action(cx.listener(|tab, _: &AddMode, _, cx| {
                tab.edit_rows(cx, |r| r.toggle_mode(Mode::Add))
            }))
            .on_action(cx.listener(|tab, _: &ExtendMode, _, cx| {
                tab.edit_rows(cx, |r| r.toggle_mode(Mode::Extend))
            }))
            .on_action(mover::<MoveFirst>(Step::First, false, cx))
            .on_action(mover::<MoveLast>(Step::Last, false, cx))
            .on_action(mover::<ExtendFirst>(Step::First, true, cx))
            .on_action(mover::<ExtendLast>(Step::Last, true, cx))
            .on_action(mover::<MoveUp>(Step::By(-1), false, cx))
            .on_action(mover::<MoveDown>(Step::By(1), false, cx))
            .on_action(mover::<MoveHome>(Step::First, false, cx))
            .on_action(mover::<MoveEnd>(Step::Last, false, cx))
            .on_action(mover::<MovePageUp>(Step::By(-PAGE), false, cx))
            .on_action(mover::<MovePageDown>(Step::By(PAGE), false, cx))
            .on_action(mover::<ExtendUp>(Step::By(-1), true, cx))
            .on_action(mover::<ExtendDown>(Step::By(1), true, cx))
            .on_action(mover::<ExtendHome>(Step::First, true, cx))
            .on_action(mover::<ExtendEnd>(Step::Last, true, cx))
            .on_action(mover::<ExtendPageUp>(Step::By(-PAGE), true, cx))
            .on_action(mover::<ExtendPageDown>(Step::By(PAGE), true, cx))
            .child(
                h_flex()
                    .gap(tokens::SP_4)
                    .px(tokens::SP_8)
                    .py(tokens::SP_4)
                    .items_center()
                    .bg(cx.theme().table)
                    .child(
                        Button::new("back")
                            .ghost()
                            .rounded(tokens::RADIUS_CONTROL)
                            .icon(IconName::ArrowLeft)
                            .tooltip("Back")
                            .accessibility_label("Back")
                            .disabled(!history.can_back())
                            .on_click(cx.listener(|tab, _, window, cx| tab.back(window, cx))),
                    )
                    .child(
                        Button::new("forward")
                            .ghost()
                            .rounded(tokens::RADIUS_CONTROL)
                            .icon(IconName::ArrowRight)
                            .tooltip("Forward")
                            .accessibility_label("Forward")
                            .disabled(!history.can_forward())
                            .on_click(cx.listener(|tab, _, window, cx| tab.forward(window, cx))),
                    )
                    .child(
                        Button::new("up")
                            .ghost()
                            .rounded(tokens::RADIUS_CONTROL)
                            .icon(IconName::ArrowUp)
                            .tooltip("Up (Backspace)")
                            .accessibility_label("Up")
                            .disabled(history.up_target().is_none())
                            .on_click(cx.listener(|tab, _, window, cx| tab.up(window, cx))),
                    )
                    .child(
                        Button::new("refresh")
                            .ghost()
                            .rounded(tokens::RADIUS_CONTROL)
                            .icon(IconName::RefreshCw)
                            .tooltip("Refresh (F5)")
                            .accessibility_label("Refresh")
                            .on_click(cx.listener(|tab, _, window, cx| tab.refresh(window, cx))),
                    )
                    .child(div().flex_1().px(tokens::SP_4).child(field(
                        &self.address,
                        "Address",
                        window,
                        cx,
                    )))
                    .child(div().w(tokens::FILTER_WIDTH).child(field(
                        &self.filter,
                        "Filter",
                        window,
                        cx,
                    )))
                    .child(
                        div().pl(tokens::SP_24).child(
                            Switch::new("hidden")
                                .label("Show hidden items")
                                .checked(self.show_hidden)
                                .on_click(
                                    cx.listener(|tab, _: &bool, _, cx| tab.toggle_hidden(cx)),
                                ),
                        ),
                    ),
            )
            .children(self.search.as_ref().map(|search| {
                h_flex()
                    .gap(tokens::SP_8)
                    .px(tokens::SP_8)
                    .pb(tokens::SP_4)
                    .child(Self::search_summary(search))
                    .child(
                        Button::new("search-stop")
                            .ghost()
                            .label(if search.running {
                                "Stop"
                            } else {
                                "Close results"
                            })
                            .on_click(
                                cx.listener(|tab, _, window, cx| tab.cancel_prompt(window, cx)),
                            ),
                    )
            }))
            .children(self.error.iter().chain(self.notice.iter()).map(|message| {
                div()
                    .px(tokens::SP_8)
                    .pb(tokens::SP_4)
                    .text_color(cx.theme().danger)
                    .child(message.clone())
            }))
            .children(self.prompt.as_ref().map(|prompt| {
                match prompt {
                    Prompt::Rename { input, .. } => h_flex()
                        .gap(tokens::SP_8)
                        .px(tokens::SP_8)
                        .pb(tokens::SP_4)
                        .child("Rename to")
                        .child(
                            div()
                                .flex_1()
                                .child(Input::new(input).aria_label("New name")),
                        )
                        .child(Button::new("rename-ok").label("Rename").on_click(
                            cx.listener(|tab, _, window, cx| tab.commit_rename(window, cx)),
                        ))
                        .child(
                            Button::new("rename-cancel")
                                .ghost()
                                .label("Cancel")
                                .on_click(
                                    cx.listener(|tab, _, window, cx| tab.cancel_prompt(window, cx)),
                                ),
                        )
                        .into_any_element(),
                    Prompt::ConfirmDelete(entries) => h_flex()
                        .gap(tokens::SP_8)
                        .px(tokens::SP_8)
                        .pb(tokens::SP_4)
                        .child(format!(
                            "Delete {} item(s) permanently? This cannot be undone.",
                            entries.len()
                        ))
                        .child(Button::new("delete-ok").label("Delete").on_click(
                            cx.listener(|tab, _, window, cx| tab.confirm_delete(window, cx)),
                        ))
                        .child(
                            Button::new("delete-cancel")
                                .ghost()
                                .label("Cancel")
                                .on_click(
                                    cx.listener(|tab, _, window, cx| tab.cancel_prompt(window, cx)),
                                ),
                        )
                        .into_any_element(),
                }
            }))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .border_2()
                    .border_color(if list_ring {
                        ring
                    } else {
                        gpui_kit::transparent_black()
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|tab, _, window, cx| tab.focus.focus(window, cx)),
                    )
                    .child(DataTable::new(&self.table).bordered(false)),
            )
            .child(self.status_bar(cx))
    }
}

#[cfg(test)]
mod tests {
    use super::{Prompt, Tab};
    use crate::model::listing::tests::TempDir;
    use crate::shell::clipboard::Effect;
    use crate::shell::fileop::{Delete, Ui};
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{Focusable as _, TestAppContext};
    use std::fs;
    use std::path::PathBuf;

    fn setup(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::ui::app::bind_keys(cx);
        });
    }

    fn sorted(mut v: Vec<String>) -> Vec<String> {
        v.sort();
        v
    }

    fn empty_message(
        tab: &gpui_kit::Entity<Tab>,
        cx: &mut gpui_kit::VisualTestContext,
    ) -> Option<String> {
        tab.read_with(cx, |t, cx| t.table.read(cx).delegate().empty_message())
    }

    #[gpui_kit::test]
    fn an_empty_folder_says_so_and_a_filled_one_does_not(cx: &mut TestAppContext) {
        setup(cx);
        let a = TempDir::new("tab-empty");
        let start = a.0.clone();
        let (tab, cx) = cx.add_window_view(|window, cx| Tab::new(start, window, cx));
        cx.run_until_parked();
        assert_eq!(
            empty_message(&tab, cx).as_deref(),
            Some("This folder is empty")
        );
        fs::write(a.0.join("x.txt"), b"x").unwrap();
        cx.update(|window, cx| tab.update(cx, |t, cx| t.refresh(window, cx)));
        cx.run_until_parked();
        assert_eq!(empty_message(&tab, cx), None);
    }

    #[gpui_kit::test]
    fn an_unreadable_folder_says_why_in_the_list(cx: &mut TestAppContext) {
        setup(cx);
        let a = TempDir::new("tab-gone");
        let gone = a.0.join("gone");
        let (tab, cx) = cx.add_window_view(|window, cx| Tab::new(gone.clone(), window, cx));
        cx.run_until_parked();
        let message = empty_message(&tab, cx).unwrap();
        assert!(message.starts_with("Cannot open"), "{message}");
        // Reading it fine again clears the message.
        fs::create_dir(&gone).unwrap();
        cx.update(|window, cx| tab.update(cx, |t, cx| t.refresh(window, cx)));
        cx.run_until_parked();
        assert_eq!(
            empty_message(&tab, cx).as_deref(),
            Some("This folder is empty")
        );
    }

    #[gpui_kit::test]
    fn toolbar_buttons_have_accessible_names(cx: &mut TestAppContext) {
        setup(cx);
        let a = TempDir::new("tab-a11y");
        fs::write(a.0.join("one.txt"), "x").unwrap();
        let (_tab, cx) = cx.add_window_view(|window, cx| Tab::new(a.0.clone(), window, cx));
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.render_frame(cx);
            for (id, name) in [
                ("back", "Back"),
                ("forward", "Forward"),
                ("up", "Up"),
                ("refresh", "Refresh"),
            ] {
                assert_eq!(window.find(id).label(), Some(name), "{id}");
            }
        });
    }

    #[gpui_kit::test]
    fn typed_path_opens_that_folder(cx: &mut TestAppContext) {
        setup(cx);
        let a = TempDir::new("tab-a");
        let b = TempDir::new("tab-b");
        fs::write(b.0.join("inside.txt"), b"x").unwrap();
        let start = a.0.clone();
        let (tab, cx) = cx.add_window_view(|window, cx| Tab::new(start, window, cx));
        cx.run_until_parked();
        assert!(tab.read_with(cx, |t, cx| t.shown_names(cx)).is_empty());

        let typed = b.0.display().to_string();
        cx.update(|window, cx| {
            tab.update(cx, |t, cx| {
                t.address
                    .update(cx, |input, cx| input.set_value(typed, window, cx));
                t.go_typed(window, cx);
            });
        });
        cx.run_until_parked();
        tab.read_with(cx, |t, cx| {
            assert_eq!(t.current(), b.0.as_path());
            assert_eq!(t.shown_names(cx), ["inside.txt"]);
            assert!(t.error().is_none());
        });
    }

    #[gpui_kit::test]
    fn typed_missing_path_shows_error_and_keeps_folder(cx: &mut TestAppContext) {
        setup(cx);
        let a = TempDir::new("tab-missing");
        fs::write(a.0.join("stay.txt"), b"x").unwrap();
        let start = a.0.clone();
        let (tab, cx) = cx.add_window_view(|window, cx| Tab::new(start, window, cx));
        cx.run_until_parked();

        let typed = a.0.join("nope").display().to_string();
        cx.update(|window, cx| {
            tab.update(cx, |t, cx| {
                t.address
                    .update(cx, |input, cx| input.set_value(typed, window, cx));
                t.go_typed(window, cx);
            });
        });
        cx.run_until_parked();
        tab.read_with(cx, |t, cx| {
            assert_eq!(t.current(), a.0.as_path());
            assert_eq!(t.shown_names(cx), ["stay.txt"]);
            assert!(t.error().unwrap().contains("nope"));
            assert!(!t.history.can_back());
        });
    }

    #[gpui_kit::test]
    fn back_forward_up_and_refresh(cx: &mut TestAppContext) {
        setup(cx);
        let a = TempDir::new("tab-nav");
        let sub = a.0.join("sub");
        fs::create_dir(&sub).unwrap();
        let start = a.0.clone();
        let (tab, cx) = cx.add_window_view(|window, cx| Tab::new(start, window, cx));
        cx.run_until_parked();

        cx.update(|window, cx| tab.update(cx, |t, cx| t.open(sub.clone(), window, cx)));
        cx.run_until_parked();
        assert_eq!(tab.read_with(cx, |t, _| t.current().to_path_buf()), sub);
        cx.update(|window, cx| tab.update(cx, |t, cx| t.back(window, cx)));
        cx.run_until_parked();
        assert_eq!(tab.read_with(cx, |t, _| t.current().to_path_buf()), a.0);
        cx.update(|window, cx| tab.update(cx, |t, cx| t.forward(window, cx)));
        cx.run_until_parked();
        assert_eq!(tab.read_with(cx, |t, _| t.current().to_path_buf()), sub);
        cx.update(|window, cx| tab.update(cx, |t, cx| t.up(window, cx)));
        cx.run_until_parked();
        assert_eq!(tab.read_with(cx, |t, _| t.current().to_path_buf()), a.0);

        fs::write(a.0.join("new.txt"), b"x").unwrap();
        cx.update(|window, cx| tab.update(cx, |t, cx| t.refresh(window, cx)));
        cx.run_until_parked();
        let names = tab.read_with(cx, |t, cx| t.shown_names(cx));
        assert_eq!(sorted(names), ["new.txt", "sub"]);
    }

    fn names(tab: &gpui_kit::Entity<Tab>, cx: &mut gpui_kit::VisualTestContext) -> Vec<String> {
        tab.read_with(cx, |t, cx| {
            t.selected_entries(cx).into_iter().map(|e| e.name).collect()
        })
    }

    #[gpui_kit::test]
    fn clicks_select_rows_and_ctrl_a_selects_all(cx: &mut TestAppContext) {
        setup(cx);
        let a = TempDir::new("tab-select");
        for name in ["a.txt", "b.txt", "c.txt", "d.txt"] {
            fs::write(a.0.join(name), b"x").unwrap();
        }
        let start = a.0.clone();
        let (tab, cx) = cx.add_window_view(|window, cx| Tab::new(start, window, cx));
        cx.run_until_parked();
        let ctrl = cx.update(|_, cx| gpui_kit::Modifiers::secondary_key(cx));

        cx.update(|window, cx| window.click(("row", 1usize), cx));
        assert_eq!(names(&tab, cx), ["b.txt"]);
        cx.update(|window, cx| window.click_with_modifiers(("row", 3usize), ctrl, cx));
        assert_eq!(names(&tab, cx), ["b.txt", "d.txt"]);
        cx.update(|window, cx| window.click_with_modifiers(("row", 1usize), ctrl, cx));
        assert_eq!(names(&tab, cx), ["d.txt"]);
        cx.update(|window, cx| window.click(("row", 0usize), cx));
        cx.update(|window, cx| {
            window.click_with_modifiers(("row", 2usize), gpui_kit::Modifiers::shift(), cx)
        });
        assert_eq!(names(&tab, cx), ["a.txt", "b.txt", "c.txt"]);
        cx.update(|window, cx| window.press("ctrl-a", cx));
        assert_eq!(names(&tab, cx).len(), 4);
    }

    #[gpui_kit::test]
    fn arrow_keys_move_selection_and_backspace_goes_up(cx: &mut TestAppContext) {
        setup(cx);
        let a = TempDir::new("tab-keys");
        let sub = a.0.join("sub");
        fs::create_dir(&sub).unwrap();
        for name in ["a.txt", "b.txt", "c.txt", "d.txt"] {
            fs::write(sub.join(name), b"x").unwrap();
        }
        let start = sub.clone();
        let (tab, cx) = cx.add_window_view(|window, cx| Tab::new(start, window, cx));
        cx.run_until_parked();
        cx.update(|window, cx| tab.update(cx, |t, cx| t.focus_list(window, cx)));

        cx.update(|window, cx| window.press("down", cx));
        assert_eq!(names(&tab, cx), ["a.txt"]);
        cx.update(|window, cx| window.press("down", cx));
        assert_eq!(names(&tab, cx), ["b.txt"]);
        cx.update(|window, cx| window.press("shift-down", cx));
        assert_eq!(names(&tab, cx), ["b.txt", "c.txt"]);
        cx.update(|window, cx| window.press("up", cx));
        assert_eq!(
            names(&tab, cx),
            ["b.txt"],
            "Up moves from the extended end and drops the range"
        );
        cx.update(|window, cx| window.press("end", cx));
        assert_eq!(names(&tab, cx), ["d.txt"]);
        cx.update(|window, cx| window.press("shift-home", cx));
        assert_eq!(names(&tab, cx), ["a.txt", "b.txt", "c.txt", "d.txt"]);
        cx.update(|window, cx| window.press("home", cx));
        cx.update(|window, cx| window.press("pagedown", cx));
        assert_eq!(
            names(&tab, cx),
            ["d.txt"],
            "a page past the end stops at the last row"
        );
        cx.update(|window, cx| window.press("pageup", cx));
        assert_eq!(names(&tab, cx), ["a.txt"]);

        cx.update(|window, cx| window.press("backspace", cx));
        cx.run_until_parked();
        assert_eq!(tab.read_with(cx, |t, _| t.current().to_path_buf()), a.0);
        // Navigation hands the keyboard back to the list, so the keys keep working.
        cx.update(|window, cx| window.press("down", cx));
        assert_eq!(names(&tab, cx), ["sub"]);
    }

    #[gpui_kit::test]
    fn double_click_and_enter_open_a_folder_in_the_tab(cx: &mut TestAppContext) {
        setup(cx);
        let a = TempDir::new("tab-open");
        let sub = a.0.join("sub");
        fs::create_dir(&sub).unwrap();
        let start = a.0.clone();
        let (tab, cx) = cx.add_window_view(|window, cx| Tab::new(start, window, cx));
        cx.run_until_parked();

        cx.update(|window, cx| window.click(("row", 0usize), cx));
        cx.update(|window, cx| window.press("enter", cx));
        cx.run_until_parked();
        assert_eq!(tab.read_with(cx, |t, _| t.current().to_path_buf()), sub);
        assert!(names(&tab, cx).is_empty());

        cx.update(|window, cx| tab.update(cx, |t, cx| t.back(window, cx)));
        cx.run_until_parked();
        cx.update(|window, cx| window.double_click(("row", 0usize), cx));
        cx.run_until_parked();
        assert_eq!(tab.read_with(cx, |t, _| t.current().to_path_buf()), sub);
    }

    #[gpui_kit::test]
    fn system32_lists_without_blocking(cx: &mut TestAppContext) {
        setup(cx);
        let (tab, cx) =
            cx.add_window_view(|window, cx| Tab::new("C:\\Windows\\System32".into(), window, cx));
        cx.run_until_parked();
        let names = tab.read_with(cx, |t, cx| t.shown_names(cx));
        assert!(names.len() > 1000);
        assert!(tab.read_with(cx, |t, _| t.error().is_none()));
    }

    #[gpui_kit::test]
    fn hidden_toggle_shows_hidden_file(cx: &mut TestAppContext) {
        setup(cx);
        let a = TempDir::new("tab-hidden");
        fs::write(a.0.join("secret.txt"), b"x").unwrap();
        let status = std::process::Command::new("attrib")
            .arg("+h")
            .arg(a.0.join("secret.txt"))
            .status()
            .unwrap();
        assert!(status.success());
        let start = a.0.clone();
        let (tab, cx) = cx.add_window_view(|window, cx| Tab::new(start, window, cx));
        cx.run_until_parked();
        assert!(tab.read_with(cx, |t, cx| t.shown_names(cx)).is_empty());
        tab.update(cx, |t, cx| t.toggle_hidden(cx));
        assert_eq!(tab.read_with(cx, |t, cx| t.shown_names(cx)), ["secret.txt"]);
    }
    fn hidden_tab(
        cx: &mut TestAppContext,
        start: PathBuf,
    ) -> (gpui_kit::Entity<Tab>, &mut gpui_kit::VisualTestContext) {
        setup(cx);
        let (tab, cx) = cx.add_window_view(|window, cx| Tab::new(start, window, cx));
        tab.update(cx, |t, _| {
            t.ui = Ui::Hide;
            t.undo_delete = Delete::Permanent;
        });
        cx.run_until_parked();
        (tab, cx)
    }

    #[gpui_kit::test]
    fn new_folder_numbers_selects_and_starts_rename(cx: &mut TestAppContext) {
        let a = TempDir::new("tab-newfolder");
        let (tab, cx) = hidden_tab(cx, a.0.clone());
        cx.update(|window, cx| tab.update(cx, |t, cx| t.new_folder(window, cx)));
        cx.run_until_parked();
        assert!(a.0.join("New folder").is_dir());
        assert_eq!(names(&tab, cx), ["New folder"]);
        assert!(tab.read_with(cx, |t, _| matches!(t.prompt, Some(Prompt::Rename { .. }))));

        cx.update(|window, cx| tab.update(cx, |t, cx| t.new_folder(window, cx)));
        cx.run_until_parked();
        assert!(a.0.join("New folder (2)").is_dir());
        assert_eq!(names(&tab, cx), ["New folder (2)"]);
    }

    fn type_name(tab: &gpui_kit::Entity<Tab>, text: &str, cx: &mut gpui_kit::VisualTestContext) {
        let text = text.to_string();
        cx.update(|window, cx| {
            tab.update(cx, |t, cx| {
                if let Some(Prompt::Rename { input, .. }) = &t.prompt {
                    input.update(cx, |i, cx| i.set_value(text, window, cx));
                }
                t.commit_rename(window, cx);
            })
        });
        cx.run_until_parked();
    }

    #[gpui_kit::test]
    fn rename_validates_applies_and_undoes(cx: &mut TestAppContext) {
        let a = TempDir::new("tab-rename");
        fs::write(a.0.join("a.txt"), b"x").unwrap();
        let (tab, cx) = hidden_tab(cx, a.0.clone());
        cx.update(|window, cx| window.click(("row", 0usize), cx));
        cx.update(|window, cx| window.press("f2", cx));
        assert!(tab.read_with(cx, |t, _| t.prompt.is_some()));

        for bad in ["a:b", "CON", "", "x."] {
            type_name(&tab, bad, cx);
            assert!(a.0.join("a.txt").exists(), "{bad}");
            assert!(
                tab.read_with(cx, |t, _| t.notice().is_some() && t.prompt.is_some()),
                "{bad}"
            );
        }
        type_name(&tab, "b.txt", cx);
        assert!(!a.0.join("a.txt").exists() && a.0.join("b.txt").exists());
        assert_eq!(tab.read_with(cx, |t, cx| t.shown_names(cx)), ["b.txt"]);
        assert_eq!(names(&tab, cx), ["b.txt"]);

        cx.update(|window, cx| window.press("ctrl-z", cx));
        cx.run_until_parked();
        assert!(a.0.join("a.txt").exists() && !a.0.join("b.txt").exists());
        assert_eq!(tab.read_with(cx, |t, cx| t.shown_names(cx)), ["a.txt"]);
    }

    #[gpui_kit::test]
    fn rename_onto_existing_name_is_reported_and_keeps_both(cx: &mut TestAppContext) {
        let a = TempDir::new("tab-rename-clash");
        fs::write(a.0.join("a.txt"), b"a").unwrap();
        fs::write(a.0.join("b.txt"), b"b").unwrap();
        let (tab, cx) = hidden_tab(cx, a.0.clone());
        cx.update(|window, cx| window.click(("row", 0usize), cx));
        cx.update(|window, cx| window.press("f2", cx));
        type_name(&tab, "b.txt", cx);
        assert_eq!(fs::read_to_string(a.0.join("b.txt")).unwrap(), "b");
        assert!(a.0.join("a.txt").exists());
        assert!(tab.read_with(cx, |t, _| t.notice().unwrap().contains("a.txt")));
    }

    #[gpui_kit::test]
    fn shift_delete_asks_first_then_deletes_selected_items(cx: &mut TestAppContext) {
        let a = TempDir::new("tab-delete");
        for n in ["a.txt", "b.txt", "c.txt"] {
            fs::write(a.0.join(n), b"x").unwrap();
        }
        let (tab, cx) = hidden_tab(cx, a.0.clone());
        let ctrl = cx.update(|_, cx| gpui_kit::Modifiers::secondary_key(cx));
        cx.update(|window, cx| window.click(("row", 0usize), cx));
        cx.update(|window, cx| window.click_with_modifiers(("row", 2usize), ctrl, cx));

        cx.update(|window, cx| window.press("shift-delete", cx));
        assert!(
            a.0.join("a.txt").exists(),
            "nothing is deleted before the user confirms"
        );
        cx.update(|window, cx| window.press("escape", cx));
        assert!(tab.read_with(cx, |t, _| t.prompt.is_none()));
        assert!(a.0.join("a.txt").exists());

        cx.update(|window, cx| window.press("shift-delete", cx));
        cx.update(|window, cx| tab.update(cx, |t, cx| t.confirm_delete(window, cx)));
        cx.run_until_parked();
        assert!(
            !a.0.join("a.txt").exists()
                && !a.0.join("c.txt").exists()
                && a.0.join("b.txt").exists()
        );
        assert_eq!(tab.read_with(cx, |t, cx| t.shown_names(cx)), ["b.txt"]);
    }

    #[gpui_kit::test]
    fn paste_copies_or_moves_and_undo_reverses(cx: &mut TestAppContext) {
        let a = TempDir::new("tab-paste");
        let from = a.0.join("from");
        let to = a.0.join("to");
        fs::create_dir_all(&from).unwrap();
        fs::create_dir_all(&to).unwrap();
        fs::write(from.join("one.txt"), b"1").unwrap();
        fs::write(from.join("two.txt"), b"2").unwrap();
        let (tab, cx) = hidden_tab(cx, to.clone());
        cx.update(|window, cx| tab.update(cx, |t, cx| t.focus.focus(window, cx)));
        let one = vec![from.join("one.txt")];
        let two = vec![from.join("two.txt")];

        cx.update(|window, cx| {
            tab.update(cx, |t, cx| t.paste_items(&one, Effect::Copy, window, cx))
        });
        cx.run_until_parked();
        assert!(from.join("one.txt").exists() && to.join("one.txt").exists());
        assert_eq!(names(&tab, cx), ["one.txt"]);
        cx.update(|window, cx| window.press("ctrl-z", cx));
        cx.run_until_parked();
        assert!(from.join("one.txt").exists() && !to.join("one.txt").exists());

        cx.update(|window, cx| {
            tab.update(cx, |t, cx| t.paste_items(&two, Effect::Move, window, cx))
        });
        cx.run_until_parked();
        assert!(!from.join("two.txt").exists() && to.join("two.txt").exists());
        cx.update(|window, cx| window.press("ctrl-z", cx));
        cx.run_until_parked();
        assert!(from.join("two.txt").exists() && !to.join("two.txt").exists());
    }

    #[gpui_kit::test]
    fn paste_onto_existing_name_never_overwrites(cx: &mut TestAppContext) {
        let a = TempDir::new("tab-paste-clash");
        let from = a.0.join("from");
        let to = a.0.join("to");
        fs::create_dir_all(&from).unwrap();
        fs::create_dir_all(&to).unwrap();
        fs::write(from.join("a.txt"), b"new").unwrap();
        fs::write(to.join("a.txt"), b"old").unwrap();
        let (tab, cx) = hidden_tab(cx, to.clone());
        let items = vec![from.join("a.txt")];
        cx.update(|window, cx| {
            tab.update(cx, |t, cx| t.paste_items(&items, Effect::Copy, window, cx))
        });
        cx.run_until_parked();
        assert_eq!(fs::read_to_string(to.join("a.txt")).unwrap(), "old");
        cx.update(|window, cx| window.press("ctrl-z", cx));
        cx.run_until_parked();
        assert_eq!(
            fs::read_to_string(to.join("a.txt")).unwrap(),
            "old",
            "undo must not delete a file cairn did not create"
        );
    }

    fn type_filter(tab: &gpui_kit::Entity<Tab>, text: &str, cx: &mut gpui_kit::VisualTestContext) {
        let text = text.to_string();
        cx.update(|window, cx| {
            tab.update(cx, |t, cx| {
                t.filter.update(cx, |i, cx| i.replace_all(text, window, cx))
            })
        });
        cx.run_until_parked();
    }

    // Lets the pull loop take what the walk found; each round is one 50 ms tick of the test clock.
    fn pump_search(cx: &mut gpui_kit::VisualTestContext) {
        for _ in 0..5 {
            cx.executor().advance_clock(super::PULL_EVERY);
            cx.run_until_parked();
        }
    }

    fn start_search(tab: &gpui_kit::Entity<Tab>, text: &str, cx: &mut gpui_kit::VisualTestContext) {
        type_filter(tab, text, cx);
        cx.update(|window, cx| tab.update(cx, |t, cx| t.start_search(window, cx)));
    }

    fn summary(
        tab: &gpui_kit::Entity<Tab>,
        cx: &mut gpui_kit::VisualTestContext,
    ) -> Option<(bool, usize, usize)> {
        tab.read_with(cx, |t, _| {
            t.search.as_ref().map(|s| (s.running, s.found, s.skipped))
        })
    }

    #[gpui_kit::test]
    fn filter_box_narrows_the_folder_as_you_type(cx: &mut TestAppContext) {
        let a = TempDir::new("tab-filter");
        fs::write(a.0.join("report.docx"), b"x").unwrap();
        fs::write(a.0.join("photo.jpg"), b"x").unwrap();
        let (tab, cx) = hidden_tab(cx, a.0.clone());
        assert_eq!(
            sorted(tab.read_with(cx, |t, cx| t.shown_names(cx))),
            ["photo.jpg", "report.docx"]
        );
        type_filter(&tab, "REP", cx);
        assert_eq!(
            tab.read_with(cx, |t, cx| t.shown_names(cx)),
            ["report.docx"]
        );
        type_filter(&tab, "", cx);
        assert_eq!(
            sorted(tab.read_with(cx, |t, cx| t.shown_names(cx))),
            ["photo.jpg", "report.docx"]
        );
    }

    #[gpui_kit::test]
    fn filter_clears_when_leaving_the_folder_but_survives_refresh(cx: &mut TestAppContext) {
        let a = TempDir::new("tab-filter-leave");
        fs::create_dir(a.0.join("sub")).unwrap();
        fs::write(a.0.join("sub").join("x.txt"), b"x").unwrap();
        fs::write(a.0.join("keep.txt"), b"x").unwrap();
        let (tab, cx) = hidden_tab(cx, a.0.clone());
        type_filter(&tab, "keep", cx);
        cx.update(|window, cx| tab.update(cx, |t, cx| t.refresh(window, cx)));
        cx.run_until_parked();
        assert_eq!(tab.read_with(cx, |t, cx| t.shown_names(cx)), ["keep.txt"]);
        cx.update(|window, cx| tab.update(cx, |t, cx| t.open(a.0.join("sub"), window, cx)));
        cx.run_until_parked();
        assert_eq!(tab.read_with(cx, |t, cx| t.shown_names(cx)), ["x.txt"]);
        assert_eq!(
            tab.read_with(cx, |t, cx| t.filter.read(cx).value().to_string()),
            ""
        );
    }

    #[gpui_kit::test]
    fn search_streams_nested_results_and_opens_one(cx: &mut TestAppContext) {
        let a = TempDir::new("tab-search");
        fs::create_dir_all(a.0.join("one").join("two").join("three")).unwrap();
        fs::write(
            a.0.join("one").join("two").join("three").join("notes.md"),
            b"x",
        )
        .unwrap();
        fs::write(a.0.join("other.txt"), b"x").unwrap();
        let (tab, cx) = hidden_tab(cx, a.0.clone());
        start_search(&tab, "notes", cx);
        assert_eq!(summary(&tab, cx), Some((true, 0, 0)));
        pump_search(cx);
        assert_eq!(summary(&tab, cx), Some((false, 1, 0)));
        assert_eq!(
            tab.read_with(cx, |t, cx| t.shown_names(cx)),
            ["one\\two\\three\\notes.md"]
        );

        // A folder result opens in this tab, like one from a listing.
        start_search(&tab, "three", cx);
        pump_search(cx);
        cx.update(|window, cx| tab.update(cx, |t, cx| t.open_row(0, window, cx)));
        cx.run_until_parked();
        assert_eq!(
            tab.read_with(cx, |t, _| t.current().to_path_buf()),
            a.0.join("one").join("two").join("three")
        );
        assert!(
            tab.read_with(cx, |t, _| t.search.is_none()),
            "leaving the folder ends the search"
        );
        assert_eq!(tab.read_with(cx, |t, cx| t.shown_names(cx)), ["notes.md"]);
    }

    #[gpui_kit::test]
    fn a_new_search_replaces_the_old_one(cx: &mut TestAppContext) {
        let a = TempDir::new("tab-search-new");
        fs::write(a.0.join("apple.txt"), b"x").unwrap();
        fs::write(a.0.join("berry.txt"), b"x").unwrap();
        let (tab, cx) = hidden_tab(cx, a.0.clone());
        start_search(&tab, "apple", cx);
        start_search(&tab, "berry", cx);
        pump_search(cx);
        assert_eq!(tab.read_with(cx, |t, cx| t.shown_names(cx)), ["berry.txt"]);
        assert_eq!(summary(&tab, cx), Some((false, 1, 0)));
    }

    #[gpui_kit::test]
    fn escape_stops_a_search_then_closes_the_results(cx: &mut TestAppContext) {
        let a = TempDir::new("tab-search-escape");
        for n in 0..50 {
            fs::write(a.0.join(format!("match{n}.txt")), b"x").unwrap();
        }
        fs::write(a.0.join("other.dat"), b"x").unwrap();
        let (tab, cx) = hidden_tab(cx, a.0.clone());
        cx.update(|window, cx| tab.update(cx, |t, cx| t.focus.focus(window, cx)));
        start_search(&tab, "match", cx);
        cx.update(|window, cx| window.press("escape", cx));
        pump_search(cx);
        let (running, found, _) = summary(&tab, cx).unwrap();
        assert!(
            !running && found < 50,
            "stopped before the walk read anything"
        );
        cx.update(|window, cx| window.press("escape", cx));
        assert!(summary(&tab, cx).is_none());
        assert_eq!(
            tab.read_with(cx, |t, cx| t.shown_names(cx)).len(),
            50,
            "the folder listing is back, still narrowed by the filter"
        );
    }

    #[gpui_kit::test]
    fn search_with_an_empty_box_does_nothing(cx: &mut TestAppContext) {
        let a = TempDir::new("tab-search-empty");
        fs::write(a.0.join("a.txt"), b"x").unwrap();
        let (tab, cx) = hidden_tab(cx, a.0.clone());
        start_search(&tab, "  ", cx);
        assert!(summary(&tab, cx).is_none());
    }

    #[gpui_kit::test]
    fn failed_delete_is_reported_and_file_stays_listed(cx: &mut TestAppContext) {
        use std::os::windows::fs::OpenOptionsExt;
        let a = TempDir::new("tab-locked");
        let file = a.0.join("busy.txt");
        fs::write(&file, b"x").unwrap();
        let _held = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&file)
            .unwrap();
        let (tab, cx) = hidden_tab(cx, a.0.clone());
        cx.update(|window, cx| window.click(("row", 0usize), cx));
        cx.update(|window, cx| window.press("shift-delete", cx));
        cx.update(|window, cx| tab.update(cx, |t, cx| t.confirm_delete(window, cx)));
        cx.run_until_parked();
        assert!(file.exists());
        assert_eq!(tab.read_with(cx, |t, cx| t.shown_names(cx)), ["busy.txt"]);
        assert!(tab.read_with(cx, |t, _| t.notice().is_some()));
    }

    #[gpui_kit::test]
    fn text_boxes_keep_their_keys_when_a_binding_uses_them(cx: &mut TestAppContext) {
        let a = TempDir::new("tab-textkeys");
        fs::create_dir(a.0.join("zsub")).unwrap();
        let (tab, cx) = hidden_tab(cx, a.0.clone());
        let user = |k: &str, c: &str| (k.to_string(), Some(c.to_string()));
        cx.update(|_, cx| {
            let shortcuts = [
                user("space", "open"),
                user("d", "delete"),
                user("shift-space", "select_all"),
            ];
            assert!(crate::ui::keys::install(cx, &shortcuts, None).is_empty());
        });
        cx.update(|window, cx| {
            tab.update(cx, |t, cx| t.filter.update(cx, |f, cx| f.focus(window, cx)))
        });
        let value = |tab: &gpui_kit::Entity<Tab>, cx: &mut gpui_kit::VisualTestContext| {
            tab.read_with(cx, |t, cx| t.filter.read(cx).value().to_string())
        };
        cx.update(|window, cx| window.input("a d b", cx));
        assert_eq!(value(&tab, cx), "a d b");
        cx.update(|window, cx| window.press("backspace", cx));
        assert_eq!(value(&tab, cx), "a d ");
        cx.update(|window, cx| window.press("home", cx));
        cx.update(|window, cx| window.input("x", cx));
        assert_eq!(value(&tab, cx), "xa d ");
        cx.update(|window, cx| window.press("end", cx));
        cx.update(|window, cx| window.input("y", cx));
        assert_eq!(value(&tab, cx), "xa d y");
        cx.update(|window, cx| window.press("ctrl-a", cx));
        cx.update(|window, cx| window.input("z", cx));
        assert_eq!(value(&tab, cx), "z");
        assert_eq!(tab.read_with(cx, |t, _| t.current().to_path_buf()), a.0);

        // The same key still works from the list.
        cx.update(|window, cx| tab.update(cx, |t, cx| t.focus.focus(window, cx)));
        cx.update(|window, cx| window.click(("row", 0usize), cx));
        cx.update(|window, cx| window.press("space", cx));
        cx.run_until_parked();
        assert_eq!(
            tab.read_with(cx, |t, _| t.current().to_path_buf()),
            a.0.join("zsub")
        );
    }

    fn long_folder<'a>(
        cx: &'a mut TestAppContext,
        tag: &str,
        n: usize,
    ) -> (
        TempDir,
        gpui_kit::Entity<Tab>,
        &'a mut gpui_kit::VisualTestContext,
    ) {
        let a = TempDir::new(&format!("tab-long-{tag}"));
        for i in 0..n {
            fs::write(a.0.join(format!("f{i:03}.txt")), b"x").unwrap();
        }
        let (tab, cx) = hidden_tab(cx, a.0.clone());
        cx.update(|window, cx| tab.update(cx, |t, cx| t.focus_list(window, cx)));
        (a, tab, cx)
    }

    fn press(cx: &mut gpui_kit::VisualTestContext, key: &str) {
        cx.update(|window, cx| window.press(key, cx));
    }

    #[gpui_kit::test]
    fn ctrl_arrows_jump_to_the_ends_of_a_long_folder(cx: &mut TestAppContext) {
        let (_a, tab, cx) = long_folder(cx, "jump", 500);
        press(cx, "down");
        assert_eq!(names(&tab, cx), ["f000.txt"]);
        press(cx, "ctrl-down");
        assert_eq!(names(&tab, cx), ["f499.txt"]);
        let shown = tab.read_with(cx, |t, cx| t.table.read(cx).visible_range().rows().clone());
        assert!(shown.contains(&499), "{shown:?}");
        press(cx, "ctrl-up");
        assert_eq!(names(&tab, cx), ["f000.txt"]);
        press(cx, "ctrl-end");
        assert_eq!(names(&tab, cx), ["f499.txt"]);
        press(cx, "ctrl-home");
        for _ in 0..39 {
            press(cx, "down");
        }
        press(cx, "ctrl-shift-up");
        let got = names(&tab, cx);
        assert_eq!(
            (got.len(), got[0].as_str(), got[39].as_str()),
            (40, "f000.txt", "f039.txt")
        );
        press(cx, "ctrl-shift-end");
        assert_eq!(names(&tab, cx).len(), 461);
        press(cx, "ctrl-shift-home");
        assert_eq!(names(&tab, cx).len(), 40);
    }

    #[gpui_kit::test]
    fn shift_space_selects_one_and_ctrl_space_toggles(cx: &mut TestAppContext) {
        let (_a, tab, cx) = long_folder(cx, "one", 6);
        press(cx, "down");
        press(cx, "shift-down");
        press(cx, "shift-down");
        assert_eq!(names(&tab, cx).len(), 3);
        press(cx, "shift-space");
        assert_eq!(names(&tab, cx), ["f002.txt"]);
        press(cx, "ctrl-space");
        assert!(names(&tab, cx).is_empty());
        press(cx, "ctrl-space");
        assert_eq!(names(&tab, cx), ["f002.txt"]);
        cx.update(|window, cx| {
            window.click_with_modifiers(("row", 4usize), gpui_kit::Modifiers::secondary_key(cx), cx)
        });
        press(cx, "ctrl-space");
        assert_eq!(names(&tab, cx), ["f002.txt"], "the clicked row toggled off");
    }

    #[gpui_kit::test]
    fn add_mode_and_extend_mode_follow_the_spec(cx: &mut TestAppContext) {
        let (_a, tab, cx) = long_folder(cx, "modes", 8);
        let label = |tab: &gpui_kit::Entity<Tab>, cx: &mut gpui_kit::VisualTestContext| {
            tab.read_with(cx, |t, cx| t.mode_label(cx))
        };
        press(cx, "down");
        press(cx, "shift-f8");
        assert_eq!(label(&tab, cx), Some("Add to selection"));
        press(cx, "down");
        press(cx, "down");
        assert_eq!(names(&tab, cx), ["f000.txt"]);
        press(cx, "space");
        assert_eq!(names(&tab, cx), ["f000.txt", "f002.txt"]);
        press(cx, "space");
        assert_eq!(names(&tab, cx), ["f000.txt"]);
        press(cx, "shift-f8");
        assert_eq!(label(&tab, cx), None);
        assert_eq!(names(&tab, cx), ["f000.txt"]);
        press(cx, "shift-f8");
        press(cx, "escape");
        assert_eq!(label(&tab, cx), None);
        assert_eq!(names(&tab, cx), ["f000.txt"]);

        press(cx, "ctrl-home");
        press(cx, "f8");
        assert_eq!(label(&tab, cx), Some("Extend selection"));
        for _ in 0..3 {
            press(cx, "down");
        }
        assert_eq!(
            names(&tab, cx),
            ["f000.txt", "f001.txt", "f002.txt", "f003.txt"]
        );
        press(cx, "f8");
        assert_eq!(label(&tab, cx), None);
        press(cx, "f8");
        press(cx, "escape");
        assert_eq!(label(&tab, cx), None);
        press(cx, "down");
        assert_eq!(names(&tab, cx), ["f004.txt"]);
    }

    #[gpui_kit::test]
    fn space_still_types_in_the_filter_during_add_mode(cx: &mut TestAppContext) {
        let (_a, tab, cx) = long_folder(cx, "space", 3);
        press(cx, "down");
        press(cx, "shift-f8");
        cx.update(|window, cx| {
            tab.update(cx, |t, cx| t.filter.update(cx, |f, cx| f.focus(window, cx)))
        });
        cx.update(|window, cx| window.input("a b", cx));
        let text = tab.read_with(cx, |t, cx| t.filter.read(cx).value().to_string());
        assert_eq!(text, "a b");
    }

    #[gpui_kit::test]
    fn back_forward_go_to_and_find_keys(cx: &mut TestAppContext) {
        let a = TempDir::new("tab-newkeys");
        let sub = a.0.join("sub");
        fs::create_dir(&sub).unwrap();
        let (tab, cx) = hidden_tab(cx, a.0.clone());
        cx.update(|window, cx| tab.update(cx, |t, cx| t.open(sub.clone(), window, cx)));
        cx.run_until_parked();
        let here = |tab: &gpui_kit::Entity<Tab>, cx: &mut gpui_kit::VisualTestContext| {
            tab.read_with(cx, |t, _| t.current().to_path_buf())
        };
        press(cx, "alt-left");
        cx.run_until_parked();
        assert_eq!(here(&tab, cx), a.0);
        press(cx, "alt-right");
        cx.run_until_parked();
        assert_eq!(here(&tab, cx), sub);
        let focused =
            |tab: &gpui_kit::Entity<Tab>, cx: &mut gpui_kit::VisualTestContext, address: bool| {
                cx.update(|window, cx| {
                    let t = tab.read(cx);
                    let input = if address { &t.address } else { &t.filter };
                    input.read(cx).focus_handle(cx).is_focused(window)
                })
            };
        press(cx, "ctrl-l");
        assert!(focused(&tab, cx, true));
        cx.update(|window, cx| tab.update(cx, |t, cx| t.focus_list(window, cx)));
        press(cx, "ctrl-g");
        assert!(focused(&tab, cx, true));
        cx.update(|window, cx| tab.update(cx, |t, cx| t.focus_list(window, cx)));
        press(cx, "ctrl-f");
        assert!(focused(&tab, cx, false));
    }

    #[gpui_kit::test]
    fn status_line_shows_the_selection_mode_and_follows_it(cx: &mut TestAppContext) {
        let (_a, tab, cx) = long_folder(cx, "statusmode", 3);
        let line = |tab: &gpui_kit::Entity<Tab>, cx: &mut gpui_kit::VisualTestContext| {
            tab.read_with(cx, |t, cx| t.status_line(cx))
        };
        assert_eq!(line(&tab, cx), "3 items");
        press(cx, "shift-f8");
        assert_eq!(line(&tab, cx), "3 items  |  Add to selection");
        press(cx, "shift-f8");
        press(cx, "f8");
        assert_eq!(line(&tab, cx), "3 items  |  Extend selection");
        press(cx, "escape");
        assert_eq!(line(&tab, cx), "3 items");
    }

    #[gpui_kit::test]
    fn keyboard_menu_opens_at_the_cursor_row_not_the_pointer(cx: &mut TestAppContext) {
        let (_a, tab, cx) = long_folder(cx, "menuat", 6);
        press(cx, "down");
        press(cx, "down");
        let at = |tab: &gpui_kit::Entity<Tab>, cx: &mut gpui_kit::VisualTestContext, row| {
            cx.update(|window, cx| tab.read(cx).menu_anchor(row, window, cx))
        };
        let first = at(&tab, cx, Some(0)).expect("the list has been laid out");
        let third = at(&tab, cx, Some(2)).unwrap();
        assert_eq!(third.0, first.0);
        assert!(
            third.1 > first.1,
            "a lower row opens lower: {first:?} {third:?}"
        );
    }

    #[gpui_kit::test]
    fn go_to_and_find_select_all_the_text_they_focus(cx: &mut TestAppContext) {
        let (_a, tab, cx) = long_folder(cx, "selall", 3);
        cx.update(|window, cx| {
            tab.update(cx, |t, cx| {
                t.filter.update(cx, |f, cx| f.set_value("abc", window, cx));
                t.focus_list(window, cx);
                t.find(window, cx);
            })
        });
        cx.run_until_parked();
        cx.update(|window, cx| window.input("x", cx));
        assert_eq!(
            tab.read_with(cx, |t, cx| t.filter.read(cx).value().to_string()),
            "x"
        );
        let typed = tab.read_with(cx, |t, cx| t.address.read(cx).value().to_string());
        assert!(!typed.is_empty());
        cx.update(|window, cx| {
            tab.update(cx, |t, cx| {
                t.focus_list(window, cx);
                t.go_to(window, cx);
            })
        });
        cx.run_until_parked();
        cx.update(|window, cx| window.input("y", cx));
        assert_eq!(
            tab.read_with(cx, |t, cx| t.address.read(cx).value().to_string()),
            "y"
        );
    }
}
