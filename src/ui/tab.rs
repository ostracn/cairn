use crate::model::history::History;
use crate::model::entry::Entry;
use crate::model::listing::read_folder;
use crate::shell::open;
use crate::ui::app::{OpenSelected, SelectAll};
use crate::ui::rows::FolderRows;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Selectable as _, button::{Button, ButtonVariants as _}, h_flex,
    input::{Input, InputEvent, InputState},
    table::{DataTable, TableEvent, TableState},
    v_flex,
};
use gpui_kit::*;
use std::io;
use std::path::{Path, PathBuf};

/// How a finished folder read moves the history. Moves wait for the read to succeed.
#[derive(Clone, Copy)]
enum Nav {
    Visit,
    Back,
    Forward,
    Up,
    Refresh,
}

pub struct Tab {
    history: History,
    address: Entity<InputState>,
    table: Entity<TableState<FolderRows>>,
    show_hidden: bool,
    error: Option<String>,
    // Replacing the task drops the old one, so only the newest read can finish.
    load_task: Task<()>,
    _enter: Subscription,
    _row_events: Subscription,
    focus: FocusHandle,
}

impl Tab {
    pub fn new(start: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Tab {
        let address = cx.new(|cx| InputState::new(window, cx));
        let table = cx.new(|cx| {
            TableState::new(FolderRows::new(), window, cx).sortable(false).col_selectable(false).row_selectable(false)
        });
        let row_events = cx.subscribe_in(&table, window, |tab, _, event: &TableEvent, window, cx| {
            if let TableEvent::DoubleClickedRow(row) = event {
                tab.open_row(*row, window, cx);
            }
        });
        let enter = cx.subscribe_in(&address, window, |tab, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                tab.go_typed(window, cx);
            }
        });
        let mut tab = Tab {
            history: History::new(start.clone()),
            address,
            table,
            show_hidden: false,
            error: None,
            load_task: Task::ready(()),
            _enter: enter,
            _row_events: row_events,
            focus: cx.focus_handle(),
        };
        tab.load(start, Nav::Refresh, window, cx);
        tab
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
        self.load(self.history.current().to_path_buf(), Nav::Refresh, window, cx);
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
        if let [only] = entries.as_slice() && only.is_folder() {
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

    pub fn go_typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.address.read(cx).value();
        let path = PathBuf::from(text.trim().trim_matches('"'));
        self.open(path, window, cx);
    }

    fn load(&mut self, target: PathBuf, nav: Nav, window: &mut Window, cx: &mut Context<Self>) {
        let path = target.clone();
        self.load_task = cx.spawn_in(window, async move |this, cx| {
            let result = cx.background_spawn(async move { read_folder(&path) }).await;
            this.update_in(cx, |tab, window, cx| tab.finish(target, nav, result, window, cx)).ok();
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
            Err(e) => self.error = Some(format!("Cannot open {}: {e}", target.display())),
            Ok(entries) => {
                match nav {
                    Nav::Visit => self.history.visit(target.clone()),
                    Nav::Back => drop(self.history.back()),
                    Nav::Forward => drop(self.history.forward()),
                    Nav::Up => drop(self.history.up()),
                    Nav::Refresh => {}
                }
                self.error = None;
                self.table.update(cx, |table, cx| {
                    if !matches!(nav, Nav::Refresh) {
                        table.delegate_mut().clear_selection();
                    }
                    table.delegate_mut().set_entries(entries);
                    table.refresh(cx);
                });
                let text = target.display().to_string();
                self.address.update(cx, |input, cx| input.set_value(text, window, cx));
            }
        }
        cx.notify();
    }

    #[cfg(test)]
    pub fn shown_names(&self, cx: &gpui_kit::App) -> Vec<String> {
        self.table.read(cx).delegate().names().into_iter().map(String::from).collect()
    }
}

impl Render for Tab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let history = &self.history;
        v_flex()
            .size_full()
            .track_focus(&self.focus)
            .key_context("Tab")
            .on_action(cx.listener(|tab, _: &OpenSelected, window, cx| tab.open_selected(window, cx)))
            .on_action(cx.listener(|tab, _: &SelectAll, _, cx| tab.select_all(cx)))
            .child(
                h_flex()
                    .gap_2()
                    .p_2()
                    .child(
                        Button::new("back")
                            .ghost()
                            .label("<")
                            .disabled(!history.can_back())
                            .on_click(cx.listener(|tab, _, window, cx| tab.back(window, cx))),
                    )
                    .child(
                        Button::new("forward")
                            .ghost()
                            .label(">")
                            .disabled(!history.can_forward())
                            .on_click(cx.listener(|tab, _, window, cx| tab.forward(window, cx))),
                    )
                    .child(
                        Button::new("up")
                            .ghost()
                            .label("Up")
                            .disabled(history.up_target().is_none())
                            .on_click(cx.listener(|tab, _, window, cx| tab.up(window, cx))),
                    )
                    .child(div().flex_1().child(Input::new(&self.address)))
                    .child(
                        Button::new("hidden")
                            .ghost()
                            .label("Show hidden items")
                            .selected(self.show_hidden)
                            .on_click(cx.listener(|tab, _, _, cx| tab.toggle_hidden(cx))),
                    ),
            )
            .children(self.error.as_ref().map(|message| {
                div().px_2().pb_1().text_color(cx.theme().danger).child(message.clone())
            }))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .on_mouse_down(MouseButton::Left, cx.listener(|tab, _, window, cx| tab.focus.focus(window, cx)))
                    .child(DataTable::new(&self.table)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::Tab;
    use crate::model::listing::tests::TempDir;
    use gpui_kit::TestAppContext;
    use gpui_kit::test::TestWindowExt as _;
    use std::fs;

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
                t.address.update(cx, |input, cx| input.set_value(typed, window, cx));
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
                t.address.update(cx, |input, cx| input.set_value(typed, window, cx));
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
        tab.read_with(cx, |t, cx| t.selected_entries(cx).into_iter().map(|e| e.name).collect())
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
        cx.update(|window, cx| window.click_with_modifiers(("row", 2usize), gpui_kit::Modifiers::shift(), cx));
        assert_eq!(names(&tab, cx), ["a.txt", "b.txt", "c.txt"]);
        cx.update(|window, cx| window.press("ctrl-a", cx));
        assert_eq!(names(&tab, cx).len(), 4);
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
        let (tab, cx) = cx.add_window_view(|window, cx| Tab::new("C:\\Windows\\System32".into(), window, cx));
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
        let status = std::process::Command::new("attrib").arg("+h").arg(a.0.join("secret.txt")).status().unwrap();
        assert!(status.success());
        let start = a.0.clone();
        let (tab, cx) = cx.add_window_view(|window, cx| Tab::new(start, window, cx));
        cx.run_until_parked();
        assert!(tab.read_with(cx, |t, cx| t.shown_names(cx)).is_empty());
        tab.update(cx, |t, cx| t.toggle_hidden(cx));
        assert_eq!(tab.read_with(cx, |t, cx| t.shown_names(cx)), ["secret.txt"]);
    }
}
