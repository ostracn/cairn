use crate::shell::places::{self, Place};
use crate::ui::tab::Tab;
use gpui_kit::component::{
    Selectable as _, button::{Button, ButtonVariants as _}, h_flex, v_flex,
};
use gpui_kit::*;
use std::path::PathBuf;

actions!(
    cairn,
    [
        NewTab, CloseTab, NextTab, Refresh, OpenSelected, SelectAll, NewFolder, RenameSelected, DeleteSelected,
        DeletePermanently, CopySelected, CutSelected, Paste, Undo, CancelPrompt, Properties
    ]
);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-t", NewTab, Some("Explorer")),
        KeyBinding::new("ctrl-w", CloseTab, Some("Explorer")),
        KeyBinding::new("ctrl-tab", NextTab, Some("Explorer")),
        KeyBinding::new("f5", Refresh, Some("Explorer")),
        KeyBinding::new("enter", OpenSelected, Some("Tab")),
        KeyBinding::new("ctrl-a", SelectAll, Some("Tab")),
        KeyBinding::new("ctrl-shift-n", NewFolder, Some("Tab")),
        KeyBinding::new("f2", RenameSelected, Some("Tab")),
        KeyBinding::new("delete", DeleteSelected, Some("Tab")),
        KeyBinding::new("shift-delete", DeletePermanently, Some("Tab")),
        KeyBinding::new("ctrl-c", CopySelected, Some("Tab")),
        KeyBinding::new("ctrl-x", CutSelected, Some("Tab")),
        KeyBinding::new("ctrl-v", Paste, Some("Tab")),
        KeyBinding::new("ctrl-z", Undo, Some("Tab")),
        KeyBinding::new("alt-enter", Properties, Some("Tab")),
        KeyBinding::new("escape", CancelPrompt, Some("Tab")),
    ]);
}

pub struct Explorer {
    tabs: Vec<Entity<Tab>>,
    active: usize,
    known: Vec<Place>,
    drives: Vec<Place>,
    focus: FocusHandle,
}

impl Explorer {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Explorer {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let mut explorer = Explorer {
            tabs: Vec::new(),
            active: 0,
            known: places::known_folders(),
            drives: places::drives(),
            focus,
        };
        explorer.new_tab(window, cx);
        explorer
    }

    fn start_folder(&self) -> PathBuf {
        match self.known.first() {
            Some(home) => home.path.clone(),
            None => PathBuf::from("C:\\"),
        }
    }

    // A new tab opens where the current one is, like a browser's duplicate.
    pub fn new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let start = match self.tabs.get(self.active) {
            Some(tab) => tab.read(cx).current().to_path_buf(),
            None => self.start_folder(),
        };
        let tab = cx.new(|cx| Tab::new(start, window, cx));
        self.tabs.push(tab);
        self.active = self.tabs.len() - 1;
        cx.notify();
    }

    pub fn close_tab(&mut self, ix: usize, cx: &mut Context<Self>) {
        // The window always keeps one tab.
        if self.tabs.len() > 1 && ix < self.tabs.len() {
            self.tabs.remove(ix);
            self.active = self.active.min(self.tabs.len() - 1);
            cx.notify();
        }
    }

    pub fn next_tab(&mut self, cx: &mut Context<Self>) {
        self.active = (self.active + 1) % self.tabs.len();
        cx.notify();
    }

    pub fn active_tab(&self) -> &Entity<Tab> {
        &self.tabs[self.active]
    }

    fn place_button(&self, id: (&'static str, usize), place: &Place, cx: &Context<Self>) -> Button {
        let path = place.path.clone();
        Button::new(id).ghost().label(place.name.clone()).on_click(cx.listener(move |this, _, window, cx| {
            let path = path.clone();
            this.active_tab().update(cx, |tab, cx| tab.open(path, window, cx));
        }))
    }
}

impl Render for Explorer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tab_strip = self.tabs.iter().enumerate().map(|(ix, tab)| {
            h_flex()
                .child(
                    Button::new(("tab", ix))
                        .ghost()
                        .label(tab.read(cx).title())
                        .selected(ix == self.active)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.active = ix;
                            cx.notify();
                        })),
                )
                .child(
                    Button::new(("close", ix))
                        .ghost()
                        .label("x")
                        .on_click(cx.listener(move |this, _, _, cx| this.close_tab(ix, cx))),
                )
        }).collect::<Vec<_>>();
        let known = self.known.iter().enumerate().map(|(i, p)| self.place_button(("known", i), p, cx)).collect::<Vec<_>>();
        let drives = self.drives.iter().enumerate().map(|(i, p)| self.place_button(("drive", i), p, cx)).collect::<Vec<_>>();

        v_flex()
            .id("explorer")
            .key_context("Explorer")
            .track_focus(&self.focus)
            .size_full()
            .on_action(cx.listener(|this, _: &NewTab, window, cx| this.new_tab(window, cx)))
            .on_action(cx.listener(|this, _: &CloseTab, _, cx| this.close_tab(this.active, cx)))
            .on_action(cx.listener(|this, _: &NextTab, _, cx| this.next_tab(cx)))
            .on_action(cx.listener(|this, _: &Refresh, window, cx| {
                this.active_tab().update(cx, |tab, cx| tab.refresh(window, cx));
            }))
            .child(
                h_flex().children(tab_strip).child(
                    Button::new("new-tab")
                        .ghost()
                        .label("+")
                        .on_click(cx.listener(|this, _, window, cx| this.new_tab(window, cx))),
                ),
            )
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .child(v_flex().w(px(180.)).p_2().children(known).child(div().h_4()).children(drives))
                    .child(div().flex_1().min_w_0().h_full().child(self.active_tab().clone())),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::Explorer;
    use crate::model::listing::tests::TempDir;
    use gpui_kit::TestAppContext;

    #[gpui_kit::test]
    fn tabs_keep_their_own_folder_and_history(cx: &mut TestAppContext) {
        cx.update(|cx| gpui_kit::init(cx));
        let parent = TempDir::new("tabs");
        let child = parent.0.join("child");
        std::fs::create_dir(&child).unwrap();
        let (explorer, cx) = cx.add_window_view(|window, cx| Explorer::new(window, cx));
        cx.run_until_parked();

        // Point the first tab at the temp folder, then open a second tab and move it.
        let first = explorer.read_with(cx, |e, _| e.active_tab().clone());
        cx.update(|window, cx| first.update(cx, |t, cx| t.open(parent.0.clone(), window, cx)));
        cx.run_until_parked();
        cx.update(|window, cx| explorer.update(cx, |e, cx| e.new_tab(window, cx)));
        cx.run_until_parked();
        let second = explorer.read_with(cx, |e, _| e.active_tab().clone());
        cx.update(|window, cx| second.update(cx, |t, cx| t.open(child.clone(), window, cx)));
        cx.run_until_parked();

        assert_eq!(second.read_with(cx, |t, _| t.current().to_path_buf()), child);
        explorer.update(cx, |e, cx| e.next_tab(cx));
        let shown = explorer.read_with(cx, |e, _| e.active_tab().clone());
        assert_eq!(shown.read_with(cx, |t, _| t.current().to_path_buf()), parent.0);
        // The first tab's only history step is its own move to the temp folder.
        assert!(shown.read_with(cx, |t, _| t.can_back()));
        cx.update(|window, cx| second.update(cx, |t, cx| t.back(window, cx)));
        cx.run_until_parked();
        assert_eq!(second.read_with(cx, |t, _| t.current().to_path_buf()), parent.0);
        assert_eq!(shown.read_with(cx, |t, _| t.current().to_path_buf()), parent.0);
        cx.update(|window, cx| second.update(cx, |t, cx| t.back(window, cx)));
        cx.run_until_parked();
        assert_eq!(shown.read_with(cx, |t, _| t.current().to_path_buf()), parent.0);
    }

    #[gpui_kit::test]
    fn close_tab_keeps_at_least_one(cx: &mut TestAppContext) {
        cx.update(|cx| gpui_kit::init(cx));
        let (explorer, cx) = cx.add_window_view(|window, cx| Explorer::new(window, cx));
        cx.update(|window, cx| explorer.update(cx, |e, cx| e.new_tab(window, cx)));
        explorer.update(cx, |e, cx| {
            e.close_tab(1, cx);
            e.close_tab(0, cx);
        });
        assert_eq!(explorer.read_with(cx, |e, _| e.tabs.len()), 1);
    }
}
