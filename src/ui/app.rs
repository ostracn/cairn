use crate::model::{keymap, settings};
use crate::shell::open;
use crate::shell::places::{self, Place};
use crate::ui::tab::Tab;
use crate::ui::tokens;
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme as _, Collapsible, Icon, Sizable as _, TitleBar,
    button::{Button, ButtonVariants as _},
    h_flex,
    sidebar::{Sidebar, SidebarGroup, SidebarItem, SidebarMenu, SidebarMenuItem},
    tab::{Tab as TabItem, TabBar},
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::path::{Path, PathBuf};

actions!(
    cairn,
    [
        NewTab,
        CloseTab,
        NextTab,
        Refresh,
        OpenSelected,
        SelectAll,
        NewFolder,
        RenameSelected,
        DeleteSelected,
        DeletePermanently,
        CopySelected,
        CutSelected,
        Paste,
        Undo,
        CancelPrompt,
        Properties,
        GoUp,
        MoveUp,
        MoveDown,
        MoveHome,
        MoveEnd,
        MovePageUp,
        MovePageDown,
        ExtendUp,
        ExtendDown,
        ExtendHome,
        ExtendEnd,
        ExtendPageUp,
        ExtendPageDown,
        OpenInNewTab,
        SelectOne,
        ToggleSelection,
        AddMode,
        ExtendMode,
        ToggleInMode,
        MoveFirst,
        MoveLast,
        ExtendFirst,
        ExtendLast,
        PreviousTab,
        GoTo,
        Find,
        ContextMenu,
        GoBack,
        GoForward,
        ShowShortcuts
    ]
);

// Tests bind the defaults only; the real app passes the user's overrides to keys::install.
#[cfg(test)]
pub fn bind_keys(cx: &mut App) {
    super::keys::install(cx, &[], None);
}

pub struct Explorer {
    tabs: Vec<Entity<Tab>>,
    // One per tab, in the same order: a tab that navigates redraws the sidebar highlight and its title.
    watchers: Vec<Subscription>,
    active: usize,
    known: Vec<Place>,
    drives: Vec<Place>,
    focus: FocusHandle,
    // Settings problems shown above the list until dismissed.
    problems: Vec<String>,
    // The F1 list while it is open.
    shortcuts: Option<Vec<keymap::ListRow>>,
}

impl Explorer {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Explorer {
        let focus = cx.focus_handle();
        let mut explorer = Explorer {
            tabs: Vec::new(),
            watchers: Vec::new(),
            active: 0,
            known: places::known_folders(),
            drives: places::drives(),
            focus,
            problems: Vec::new(),
            shortcuts: None,
        };
        explorer.new_tab(window, cx);
        super::keys::watch(window, cx);
        explorer
    }

    #[cfg(test)]
    pub fn problems(&self) -> &[String] {
        &self.problems
    }

    pub fn set_problems(&mut self, problems: Vec<String>) {
        self.problems = problems;
    }

    #[cfg(test)]
    pub fn shortcut_rows(&self) -> Option<&[keymap::ListRow]> {
        self.shortcuts.as_deref()
    }

    /// F1: shows the list built from the defaults and the settings file as it is now, or hides it.
    fn toggle_shortcuts(&mut self, cx: &mut Context<Self>) {
        if self.shortcuts.is_some() {
            self.shortcuts = None;
        } else {
            if let Some(problems) = super::keys::reload(cx) {
                self.problems = problems;
            }
            self.shortcuts = Some(super::keys::listing(cx));
        }
        cx.notify();
    }

    fn open_settings_file(&mut self, cx: &mut Context<Self>) {
        let result = match super::keys::settings_path(cx) {
            Some(path) => settings::ensure_file(&path)
                .map_err(|e| e.to_string())
                .and_then(|()| open::open(&path).map_err(|e| e.message().to_string())),
            None => Err("APPDATA is not set".to_string()),
        };
        if let Err(error) = result {
            self.problems = vec![format!("settings: cannot open the file: {error}")];
        }
        cx.notify();
    }

    fn shortcut_panel(&self, rows: &[keymap::ListRow], cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        v_flex()
            .id("shortcut-list")
            .absolute()
            .size_full()
            .occlude()
            .overflow_y_scroll()
            .p(tokens::SP_16)
            .gap(tokens::SP_8)
            .bg(theme.popover)
            .child(
                h_flex()
                    .gap(tokens::SP_8)
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .text_size(tokens::TEXT_SUBTITLE)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Keyboard shortcuts"),
                    )
                    .child(
                        Button::new("open-settings")
                            .small()
                            .label("Open settings file")
                            .accessibility_label("Open settings file")
                            .on_click(cx.listener(|this, _, _, cx| this.open_settings_file(cx))),
                    )
                    .child(
                        Button::new("close-shortcuts")
                            .ghost()
                            .small()
                            .icon(IconName::Close)
                            .tooltip("Close (F1)")
                            .accessibility_label("Close shortcut list")
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_shortcuts(cx))),
                    ),
            )
            .children(rows.iter().map(|row| {
                let keys = if row.keys.is_empty() {
                    "none".to_string()
                } else {
                    row.keys
                        .iter()
                        .map(|(key, user)| {
                            if *user {
                                format!("{key} (yours)")
                            } else {
                                key.clone()
                            }
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                h_flex()
                    .gap(tokens::SP_16)
                    .child(
                        div()
                            .w(tokens::SIDEBAR_WIDTH)
                            .child(row.name.replace('_', " ")),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_color(theme.muted_foreground)
                            .child(keys),
                    )
            }))
    }

    fn dismiss_problems(&mut self, cx: &mut Context<Self>) {
        self.problems.clear();
        cx.notify();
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
        self.new_tab_at(start, window, cx);
    }

    /// Ctrl+Enter: the selected folder opens in a new tab; anything else does nothing.
    pub fn open_in_new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = self.active_tab().read(cx).selected_folder(cx) {
            self.new_tab_at(path, window, cx);
        }
    }

    fn new_tab_at(&mut self, start: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let tab = cx.new(|cx| Tab::new(start, window, cx));
        self.watchers.push(cx.observe(&tab, |_, _, cx| cx.notify()));
        self.tabs.push(tab);
        self.show(self.tabs.len() - 1, window, cx);
    }

    // The shown tab's file list gets the keyboard, so arrow keys work without a click.
    fn show(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.active = ix;
        self.active_tab()
            .update(cx, |tab, cx| tab.focus_list(window, cx));
        cx.notify();
    }

    pub fn close_tab(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        // The window always keeps one tab.
        if self.tabs.len() > 1 && ix < self.tabs.len() {
            self.tabs.remove(ix);
            drop(self.watchers.remove(ix));
            let keep = if ix < self.active {
                self.active - 1
            } else {
                self.active
            };
            self.show(keep.min(self.tabs.len() - 1), window, cx);
        }
    }

    pub fn next_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show((self.active + 1) % self.tabs.len(), window, cx);
    }

    pub fn previous_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show(
            (self.active + self.tabs.len() - 1) % self.tabs.len(),
            window,
            cx,
        );
    }

    pub fn active_tab(&self) -> &Entity<Tab> {
        &self.tabs[self.active]
    }

    fn place_group(
        &self,
        label: &'static str,
        places: &[Place],
        current: &Path,
        cx: &Context<Self>,
    ) -> SidebarGroup<PlaceItem> {
        let items = places.iter().enumerate().map(|(i, place)| {
            let path = place.path.clone();
            let active = place.path == current;
            let item = SidebarMenuItem::new(place.name.clone())
                .id((label, i))
                .label_style(StyleRefinement::default().text_size(tokens::TEXT_BODY))
                .icon(place_icon(&place.name))
                .active(active)
                .on_click(cx.listener(move |this, _, window, cx| {
                    let path = path.clone();
                    this.active_tab()
                        .update(cx, |tab, cx| tab.open(path, window, cx));
                }));
            PlaceItem {
                menu: SidebarMenu::new().child(item),
                active,
            }
        });
        SidebarGroup::new(label).children(items)
    }
}

#[cfg(test)]
pub fn place_icon_names() -> Vec<IconName> {
    [
        "Home",
        "Desktop",
        "Documents",
        "Downloads",
        "Pictures",
        "Music",
        "Videos",
        "C:\\",
    ]
    .into_iter()
    .map(place_icon)
    .collect()
}

fn place_icon(name: &str) -> IconName {
    match name {
        "Home" => IconName::House,
        "Desktop" => IconName::Monitor,
        "Documents" => IconName::FileText,
        "Downloads" => IconName::Download,
        "Pictures" => IconName::Image,
        "Music" => IconName::Music,
        "Videos" => IconName::Video,
        _ => IconName::HardDrive,
    }
}

/// One sidebar entry; the selected one gets an accent pill on its left edge.
#[derive(Clone)]
struct PlaceItem {
    menu: SidebarMenu,
    active: bool,
}

impl Collapsible for PlaceItem {
    fn collapsed(self, _: bool) -> Self {
        self
    }

    fn is_collapsed(&self) -> bool {
        false
    }
}

impl SidebarItem for PlaceItem {
    fn render(
        self,
        id: impl Into<ElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let pill = cx.theme().ring;
        // The pill is a flex sibling, not an overlay, so nothing can paint over it.
        h_flex()
            .h(tokens::NAV_ITEM_HEIGHT)
            .items_center()
            .child(
                div()
                    .w(tokens::PILL_WIDTH)
                    .h(tokens::PILL_HEIGHT)
                    .flex_shrink_0()
                    .rounded(tokens::PILL_WIDTH)
                    .when(self.active, |d| d.bg(pill)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(self.menu.render(id, window, cx)),
            )
    }
}

impl Explorer {
    fn problem_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .id("settings-problems")
            .w_full()
            .px(tokens::SP_16)
            .py(tokens::SP_8)
            .gap(tokens::SP_8)
            .rounded(tokens::RADIUS_PANEL)
            .items_start()
            .bg(cx.theme().popover)
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .children(self.problems.iter().map(|p| div().child(p.clone()))),
            )
            .child(
                Button::new("dismiss-problems")
                    .ghost()
                    .small()
                    .icon(IconName::Close)
                    .tooltip("Dismiss")
                    .accessibility_label("Dismiss problems")
                    .on_click(cx.listener(|this, _, _, cx| this.dismiss_problems(cx))),
            )
    }
}

impl Render for Explorer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.active_tab().read(cx).current().to_path_buf();
        let tab_items = self.tabs.iter().enumerate().map(|(ix, tab)| {
            let group = SharedString::from(format!("tab-{ix}"));
            let hover_group = group.clone();
            // A tab given an icon() drops its label, so the icon goes in as a prefix.
            TabItem::new()
                .group(group)
                .prefix(Icon::new(IconName::Folder).small())
                .label(tab.read(cx).title())
                .suffix(
                    div()
                        .when(ix != self.active, |d| {
                            d.invisible()
                                .group_hover(hover_group, |style| style.visible())
                        })
                        .child(
                            Button::new(("close", ix))
                                .ghost()
                                .xsmall()
                                .icon(IconName::Close)
                                .tooltip("Close tab (Ctrl+W)")
                                .accessibility_label("Close tab")
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    // The click must not also reach the tab underneath and select it.
                                    cx.stop_propagation();
                                    this.close_tab(ix, window, cx);
                                })),
                        ),
                )
        });
        let tab_bar = TabBar::new("tabs")
            .folder()
            .max_width(tokens::TAB_MAX_WIDTH)
            .selected_index(self.active)
            .on_click(cx.listener(|this, ix: &usize, window, cx| {
                if *ix < this.tabs.len() {
                    this.show(*ix, window, cx);
                }
            }))
            .children(tab_items)
            .suffix(
                Button::new("new-tab")
                    .ghost()
                    .small()
                    .rounded(tokens::RADIUS_CONTROL)
                    .icon(IconName::Plus)
                    .tooltip("New tab (Ctrl+T)")
                    .accessibility_label("New tab")
                    .on_click(cx.listener(|this, _, window, cx| this.new_tab(window, cx))),
            );
        let sidebar = Sidebar::<SidebarGroup<PlaceItem>>::new("places")
            .w(tokens::SIDEBAR_WIDTH)
            .collapsible(false)
            .child(self.place_group("Quick access", &self.known, &current, cx))
            .child(self.place_group("This PC", &self.drives, &current, cx));

        v_flex()
            .id("explorer")
            .key_context("Explorer")
            .track_focus(&self.focus)
            .size_full()
            .on_action(cx.listener(|this, _: &NewTab, window, cx| this.new_tab(window, cx)))
            .on_action(
                cx.listener(|this, _: &CloseTab, window, cx| {
                    this.close_tab(this.active, window, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &NextTab, window, cx| this.next_tab(window, cx)))
            .on_action(
                cx.listener(|this, _: &PreviousTab, window, cx| this.previous_tab(window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &OpenInNewTab, window, cx| this.open_in_new_tab(window, cx)),
            )
            .on_action(cx.listener(|this, _: &ShowShortcuts, _, cx| this.toggle_shortcuts(cx)))
            .capture_action(cx.listener(|this, _: &CancelPrompt, _, cx| {
                if this.shortcuts.is_some() {
                    this.shortcuts = None;
                    cx.notify();
                    cx.stop_propagation();
                }
            }))
            .on_action(cx.listener(|this, _: &Refresh, window, cx| {
                this.active_tab()
                    .update(cx, |tab, cx| tab.refresh(window, cx));
            }))
            // The bar is a window drag area on Windows; occlude keeps clicks on the tabs from becoming drags.
            .child(
                TitleBar::new().bg(cx.theme().title_bar).child(
                    h_flex()
                        .size_full()
                        .items_end()
                        .child(
                            div()
                                .w(tokens::SIDEBAR_WIDTH)
                                .flex_shrink_0()
                                .self_center()
                                .px(tokens::SP_12)
                                .text_size(tokens::TEXT_SUBTITLE)
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("cairn"),
                        )
                        .child(div().occlude().min_w_0().child(tab_bar)),
                ),
            )
            .child(
                h_flex().flex_1().min_h_0().child(sidebar).child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .when(!self.problems.is_empty(), |d| d.child(self.problem_bar(cx)))
                        .child(
                            div()
                                .relative()
                                .flex_1()
                                .min_h_0()
                                .w_full()
                                .child(self.active_tab().clone())
                                .when_some(self.shortcuts.as_deref(), |d, rows| {
                                    d.child(self.shortcut_panel(rows, cx))
                                }),
                        ),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::Explorer;
    use crate::model::listing::tests::TempDir;
    use gpui_kit::TestAppContext;
    use gpui_kit::test::TestWindowExt as _;

    #[gpui_kit::test]
    fn tabs_keep_their_own_folder_and_history(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let parent = TempDir::new("tabs");
        let child = parent.0.join("child");
        std::fs::create_dir(&child).unwrap();
        let (explorer, cx) = cx.add_window_view(Explorer::new);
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

        assert_eq!(
            second.read_with(cx, |t, _| t.current().to_path_buf()),
            child
        );
        cx.update(|window, cx| explorer.update(cx, |e, cx| e.next_tab(window, cx)));
        let shown = explorer.read_with(cx, |e, _| e.active_tab().clone());
        assert_eq!(
            shown.read_with(cx, |t, _| t.current().to_path_buf()),
            parent.0
        );
        // The first tab's only history step is its own move to the temp folder.
        assert!(shown.read_with(cx, |t, _| t.can_back()));
        cx.update(|window, cx| second.update(cx, |t, cx| t.back(window, cx)));
        cx.run_until_parked();
        assert_eq!(
            second.read_with(cx, |t, _| t.current().to_path_buf()),
            parent.0
        );
        assert_eq!(
            shown.read_with(cx, |t, _| t.current().to_path_buf()),
            parent.0
        );
        cx.update(|window, cx| second.update(cx, |t, cx| t.back(window, cx)));
        cx.run_until_parked();
        assert_eq!(
            shown.read_with(cx, |t, _| t.current().to_path_buf()),
            parent.0
        );
    }

    #[gpui_kit::test]
    fn the_file_list_has_the_keyboard_from_the_start(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            super::bind_keys(cx);
        });
        let parent = TempDir::new("start-focus");
        std::fs::write(parent.0.join("one.txt"), b"x").unwrap();
        let (explorer, cx) = cx.add_window_view(Explorer::new);
        cx.run_until_parked();
        let tab = explorer.read_with(cx, |e, _| e.active_tab().clone());
        cx.update(|window, cx| tab.update(cx, |t, cx| t.open(parent.0.clone(), window, cx)));
        cx.run_until_parked();
        // No click and no manual focus: the first key press already reaches the list.
        cx.update(|window, cx| window.press("down", cx));
        assert_eq!(tab.read_with(cx, |t, cx| t.selected_entries(cx).len()), 1);
        // A new tab takes the keyboard too.
        cx.update(|window, cx| explorer.update(cx, |e, cx| e.new_tab(window, cx)));
        cx.run_until_parked();
        cx.update(|window, cx| window.press("down", cx));
        let second = explorer.read_with(cx, |e, _| e.active_tab().clone());
        assert_eq!(
            second.read_with(cx, |t, cx| t.selected_entries(cx).len()),
            1
        );
    }

    #[gpui_kit::test]
    fn a_broken_settings_file_shows_a_dismissible_bar(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let dir = TempDir::new("settings-bar");
        let file = dir.0.join("settings.json");
        std::fs::write(&file, "{ not json").unwrap();
        let (settings, problems) = crate::model::settings::load_from(&file);
        assert!(settings.transparency, "a broken file keeps the defaults");
        let (explorer, cx) = cx.add_window_view(Explorer::new);
        cx.run_until_parked();
        assert!(explorer.read_with(cx, |e, _| e.problems.is_empty()));
        cx.update(|_, cx| {
            explorer.update(cx, |e, cx| {
                e.set_problems(problems.clone());
                cx.notify();
            })
        });
        cx.run_until_parked();
        assert_eq!(explorer.read_with(cx, |e, _| e.problems.clone()), problems);
        assert!(problems[0].contains("line 1, column"));
        cx.update(|_, cx| explorer.update(cx, |e, cx| e.dismiss_problems(cx)));
        assert!(explorer.read_with(cx, |e, _| e.problems.is_empty()));
    }

    #[gpui_kit::test]
    fn close_tab_keeps_at_least_one(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (explorer, cx) = cx.add_window_view(Explorer::new);
        cx.update(|window, cx| explorer.update(cx, |e, cx| e.new_tab(window, cx)));
        cx.update(|window, cx| {
            explorer.update(cx, |e, cx| {
                e.close_tab(1, window, cx);
                e.close_tab(0, window, cx);
            })
        });
        assert_eq!(explorer.read_with(cx, |e, _| e.tabs.len()), 1);
    }

    #[gpui_kit::test]
    fn ctrl_enter_opens_the_folder_in_a_new_tab_and_ctrl_pageup_goes_back(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            super::bind_keys(cx);
        });
        let parent = TempDir::new("tabs-newtab");
        std::fs::create_dir(parent.0.join("child")).unwrap();
        std::fs::write(parent.0.join("zfile.txt"), b"x").unwrap();
        let (explorer, cx) = cx.add_window_view(Explorer::new);
        cx.run_until_parked();
        let first = explorer.read_with(cx, |e, _| e.active_tab().clone());
        cx.update(|window, cx| first.update(cx, |t, cx| t.open(parent.0.clone(), window, cx)));
        cx.run_until_parked();
        let count =
            |cx: &mut gpui_kit::VisualTestContext| explorer.read_with(cx, |e, _| e.tabs.len());
        cx.update(|window, cx| window.press("down", cx));
        cx.update(|window, cx| window.press("ctrl-enter", cx));
        cx.run_until_parked();
        assert_eq!(count(cx), 2);
        let shown = explorer.read_with(cx, |e, _| e.active_tab().clone());
        assert_eq!(
            shown.read_with(cx, |t, _| t.current().to_path_buf()),
            parent.0.join("child")
        );
        cx.update(|window, cx| window.press("ctrl-pageup", cx));
        assert_eq!(explorer.read_with(cx, |e, _| e.active), 0);
        cx.update(|window, cx| window.press("ctrl-pageup", cx));
        assert_eq!(
            explorer.read_with(cx, |e, _| e.active),
            1,
            "wraps to the last tab"
        );
        // A file is not a folder: nothing opens.
        cx.update(|window, cx| window.press("ctrl-pageup", cx));
        cx.update(|window, cx| window.press("down", cx));
        cx.update(|window, cx| window.press("ctrl-enter", cx));
        cx.run_until_parked();
        assert_eq!(count(cx), 2);
    }

    #[gpui_kit::test]
    fn escape_closes_the_f1_list_before_anything_else(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            super::bind_keys(cx);
        });
        let (explorer, cx) = cx.add_window_view(Explorer::new);
        cx.run_until_parked();
        cx.update(|window, cx| window.press("f1", cx));
        assert!(explorer.read_with(cx, |e, _| e.shortcut_rows().is_some()));
        cx.update(|window, cx| window.press("escape", cx));
        assert!(explorer.read_with(cx, |e, _| e.shortcut_rows().is_none()));
    }

    #[gpui_kit::test]
    fn f1_list_shows_commands_with_the_users_keys_marked(cx: &mut TestAppContext) {
        let dir = crate::model::listing::tests::TempDir::new("f1-list");
        let file = dir.0.join("settings.json");
        std::fs::write(&file, r#"{"shortcuts": {"ctrl-d": "delete"}}"#).unwrap();
        cx.update(|cx| {
            gpui_kit::init(cx);
            let (s, _) = crate::model::settings::load_from(&file);
            crate::ui::keys::install(cx, &s.shortcuts, Some(file.clone()));
        });
        let (explorer, cx) = cx.add_window_view(Explorer::new);
        cx.run_until_parked();
        assert!(explorer.read_with(cx, |e, _| e.shortcut_rows().is_none()));
        explorer.update(cx, |e, cx| e.toggle_shortcuts(cx));
        cx.run_until_parked();
        let rows = explorer.read_with(cx, |e, _| e.shortcut_rows().unwrap().to_vec());
        let delete = rows.iter().find(|r| r.name == "delete").unwrap();
        assert!(delete.keys.contains(&("Ctrl+D".to_string(), true)));
        assert!(delete.keys.contains(&("Delete".to_string(), false)));
        assert!(rows.iter().any(|r| r.name == "toggle_in_mode"));
        explorer.update(cx, |e, cx| e.toggle_shortcuts(cx));
        assert!(explorer.read_with(cx, |e, _| e.shortcut_rows().is_none()));
    }
}
