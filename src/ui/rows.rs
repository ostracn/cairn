use crate::model::entry::{Entry, human_size};
use crate::model::sort::{SortKey, sort_entries};
use crate::shell::locale::short_date_time;
use crate::ui::tokens::{self, IconRole};
use chrono::{DateTime, Local};
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _, h_flex,
    table::{Column, TableDelegate, TableEvent, TableState},
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::HashSet;
use std::path::Path;

// The sort key and header of each column, in Windows Explorer's order.
const COLUMNS: [(SortKey, &str); 5] = [
    (SortKey::Name, "Name"),
    (SortKey::Modified, "Date modified"),
    (SortKey::Type, "Type"),
    (SortKey::Size, "Size"),
    // Only shown for search results; the sort key is unused because this header does not sort.
    (SortKey::Name, "Folder"),
];
const NAME: usize = 0;
const MODIFIED: usize = 1;
const TYPE: usize = 2;
const SIZE: usize = 3;
const FOLDER: usize = 4;

/// The rows of one folder as the table shows them: hidden items filtered, then sorted.
pub struct FolderRows {
    all: Vec<Entry>,
    shown: Vec<Entry>,
    key: SortKey,
    ascending: bool,
    show_hidden: bool,
    // Lower-case text a name must contain; it narrows the folder, not search results.
    filter: String,
    // While true the table shows `results`, whose names are paths below the folder.
    searching: bool,
    results: Vec<Entry>,
    // Names are unique in a folder, so selection survives sorting and refresh.
    selected: HashSet<String>,
    anchor: Option<String>,
    // The row the arrow keys move from; Shift extends the selection between it and the anchor.
    cursor: Option<String>,
    // Why the folder could not be read, shown in place of the list while it has no rows.
    unreadable: Option<String>,
    // Name stretches to fill the list; the other columns keep their width.
    name_width: Pixels,
    mode: Mode,
}

/// What the arrow keys do to the selection: nothing special, move without selecting, or extend.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Normal,
    Add,
    Extend,
}

/// How an arrow, Home, End or Page key moves the cursor row.
#[derive(Clone, Copy)]
pub enum Step {
    By(isize),
    First,
    Last,
}

// shortcut: a fixed page, not the number of rows on screen; use the table's visible range if it feels wrong.
pub const PAGE: isize = 15;

impl FolderRows {
    pub fn new() -> FolderRows {
        FolderRows {
            all: Vec::new(),
            shown: Vec::new(),
            key: SortKey::Name,
            ascending: true,
            show_hidden: false,
            filter: String::new(),
            searching: false,
            results: Vec::new(),
            selected: HashSet::new(),
            anchor: None,
            cursor: None,
            unreadable: None,
            name_width: tokens::COL_NAME_MIN,
            mode: Mode::Normal,
        }
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// The status bar's words for a keyboard selection mode; None in the normal mode.
    pub fn mode_label(&self) -> Option<&'static str> {
        match self.mode {
            Mode::Normal => None,
            Mode::Add => Some("Add to selection"),
            Mode::Extend => Some("Extend selection"),
        }
    }

    /// The same key again ends the mode. Extend mode anchors at the cursor, as Excel does.
    pub fn toggle_mode(&mut self, mode: Mode) {
        self.mode = if self.mode == mode {
            Mode::Normal
        } else {
            mode
        };
        if self.mode == Mode::Extend && self.cursor.is_some() {
            self.anchor = self.cursor.clone();
        }
    }

    pub fn end_mode(&mut self) -> bool {
        std::mem::replace(&mut self.mode, Mode::Normal) != Mode::Normal
    }

    pub fn cursor_row(&self) -> Option<usize> {
        [&self.cursor, &self.anchor]
            .into_iter()
            .flatten()
            .find_map(|n| self.shown.iter().position(|e| &e.name == n))
    }

    /// Shift+Space: only the cursor row stays selected.
    pub fn select_one(&mut self) {
        if let Some(row) = self.cursor_row() {
            self.click_row(row, false, false);
        }
    }

    /// Ctrl+Space, or Space in add mode: adds or removes the cursor row, keeping the rest.
    pub fn toggle_selection(&mut self) {
        if let Some(row) = self.cursor_row() {
            self.click_row(row, true, false);
        }
    }

    /// Sets the Name column to fit the longest visible name, as Explorer does; true when it changed.
    pub fn fit(&mut self, window_width: Pixels) -> bool {
        let longest = self
            .shown
            .iter()
            .map(|e| cell_text(e, NAME, self.searching).chars().count())
            .max()
            .unwrap_or(0);
        let fixed = tokens::COL_MODIFIED
            + tokens::COL_TYPE
            + tokens::COL_SIZE
            + if self.searching {
                tokens::COL_FOLDER
            } else {
                Pixels::ZERO
            };
        let width = name_width(
            longest,
            window_width - tokens::SIDEBAR_WIDTH - tokens::LIST_GUTTER - fixed,
        );
        let changed = (width - self.name_width).abs() >= tokens::STROKE;
        if changed {
            self.name_width = width;
        }
        changed
    }

    /// Marks the folder as unreadable (or readable again with None); the message shows while the list is empty.
    pub fn set_unreadable(&mut self, why: Option<String>) {
        self.unreadable = why;
    }

    /// What the list area says in place of rows, when there are none.
    pub fn empty_message(&self) -> Option<String> {
        if !self.shown.is_empty() {
            return None;
        }
        Some(if let Some(why) = &self.unreadable {
            why.clone()
        } else if self.searching {
            "No results".into()
        } else if !self.filter.is_empty() {
            "No items match the filter".into()
        } else {
            "This folder is empty".into()
        })
    }

    pub fn set_entries(&mut self, entries: Vec<Entry>) {
        self.all = entries;
        self.unreadable = None;
        self.rebuild();
    }

    pub fn set_show_hidden(&mut self, show: bool) {
        self.show_hidden = show;
        self.rebuild();
    }

    pub fn set_filter(&mut self, text: &str) {
        self.filter = text.to_lowercase();
        self.rebuild();
    }

    pub fn start_search(&mut self) {
        self.searching = true;
        self.results.clear();
        self.clear_selection();
        self.rebuild();
    }

    pub fn add_results(&mut self, found: Vec<Entry>) {
        self.results.extend(found);
        self.rebuild();
    }

    pub fn end_search(&mut self) {
        self.searching = false;
        self.results.clear();
        self.clear_selection();
        self.rebuild();
    }

    /// A new column sorts ascending; the same column again reverses.
    pub fn click_header(&mut self, key: SortKey) {
        self.ascending = if key == self.key {
            !self.ascending
        } else {
            true
        };
        self.key = key;
        self.rebuild();
    }

    /// How many rows the table shows.
    pub fn count(&self) -> usize {
        self.shown.len()
    }

    pub fn entry(&self, row: usize) -> Option<&Entry> {
        self.shown.get(row)
    }

    pub fn clear_selection(&mut self) {
        self.mode = Mode::Normal;
        self.selected.clear();
        self.anchor = None;
        self.cursor = None;
    }

    pub fn select_all(&mut self) {
        self.selected = self.shown.iter().map(|e| e.name.clone()).collect();
    }

    /// Select exactly these names (those still in the folder), e.g. a folder that was just made.
    pub fn select_names(&mut self, names: &[String]) {
        self.selected = self
            .shown
            .iter()
            .filter(|e| names.contains(&e.name))
            .map(|e| e.name.clone())
            .collect();
        self.anchor = names.first().cloned();
    }

    /// Every name in the folder, hidden ones too, so new names never clash with them.
    pub fn all_names(&self) -> Vec<String> {
        self.all.iter().map(|e| e.name.clone()).collect()
    }

    /// The selected entries in the order the table shows them.
    pub fn selected_entries(&self) -> Vec<Entry> {
        self.shown
            .iter()
            .filter(|e| self.selected.contains(&e.name))
            .cloned()
            .collect()
    }

    /// Plain click selects one row, Ctrl toggles it, Shift selects from the anchor row to it.
    pub fn click_row(&mut self, row: usize, ctrl: bool, shift: bool) {
        let Some(name) = self.shown.get(row).map(|e| e.name.clone()) else {
            return;
        };
        self.cursor = Some(name.clone());
        if shift {
            let from = self
                .anchor
                .as_ref()
                .and_then(|a| self.shown.iter().position(|e| &e.name == a))
                .unwrap_or(row);
            let (low, high) = (from.min(row), from.max(row));
            if !ctrl {
                self.selected.clear();
            }
            self.selected
                .extend(self.shown[low..=high].iter().map(|e| e.name.clone()));
            return;
        }
        if ctrl {
            if !self.selected.remove(&name) {
                self.selected.insert(name.clone());
            }
        } else {
            self.selected = HashSet::from([name.clone()]);
        }
        self.anchor = Some(name);
    }

    /// Moves the cursor row and selects it (Shift: extends the selection). Returns the row to scroll to.
    pub fn move_cursor(&mut self, step: Step, extend: bool) -> Option<usize> {
        let last = self.shown.len().checked_sub(1)?;
        let current = self.cursor_row();
        let row = match (step, current) {
            (Step::First, _) => 0,
            (Step::Last, _) => last,
            (Step::By(d), None) => {
                if d > 0 {
                    0
                } else {
                    last
                }
            }
            (Step::By(d), Some(at)) => at.saturating_add_signed(d).min(last),
        };
        match self.mode {
            Mode::Add => self.cursor = Some(self.shown[row].name.clone()),
            Mode::Extend => self.click_row(row, false, true),
            Mode::Normal => self.click_row(row, false, extend),
        }
        Some(row)
    }

    #[cfg(test)]
    pub fn names(&self) -> Vec<&str> {
        self.shown.iter().map(|e| e.name.as_str()).collect()
    }

    fn rebuild(&mut self) {
        let source = if self.searching {
            &self.results
        } else {
            &self.all
        };
        self.shown = source
            .iter()
            .filter(|e| self.show_hidden || !e.hidden)
            .filter(|e| self.searching || e.name.to_lowercase().contains(&self.filter))
            .cloned()
            .collect();
        sort_entries(&mut self.shown, self.key, self.ascending);
        // Rows that are hidden or gone from the folder cannot stay selected.
        let present: HashSet<&str> = self.shown.iter().map(|e| e.name.as_str()).collect();
        self.selected.retain(|name| present.contains(name.as_str()));
    }
}

/// Name column width for a longest name of `longest` characters: it fits that name, stays within
/// 240-560px, and gives way to the window when the other columns need the room (never below 240).
pub fn name_width(longest: usize, room: Pixels) -> Pixels {
    let wanted = tokens::NAME_CHAR * longest as f32 + tokens::NAME_PAD;
    wanted
        .clamp(tokens::COL_NAME_MIN, tokens::COL_NAME_MAX)
        .min(room.max(tokens::COL_NAME_MIN))
}

/// The broad kind of an item, from its extension; it picks the icon and its colour.
pub fn role_of(e: &Entry) -> IconRole {
    if e.is_folder() {
        return IconRole::Folder;
    }
    match e.extension().as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "svg" | "ico" | "tif" | "tiff"
        | "heic" | "avif" => IconRole::Image,
        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "webm" | "m4v" | "flv" => IconRole::Video,
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" | "wma" | "opus" => IconRole::Audio,
        "zip" | "rar" | "7z" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "iso" | "cab" => {
            IconRole::Archive
        }
        "rs" | "py" | "js" | "ts" | "tsx" | "jsx" | "c" | "h" | "cpp" | "hpp" | "cs" | "java"
        | "go" | "rb" | "php" | "html" | "css" | "json" | "toml" | "yaml" | "yml" | "xml"
        | "sh" | "ps1" | "bat" | "cmd" | "sql" => IconRole::Code,
        "txt" | "md" | "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "rtf"
        | "csv" | "log" => IconRole::Document,
        "exe" | "msi" | "com" | "scr" => IconRole::Executable,
        _ => IconRole::Other,
    }
}

fn role_icon(role: IconRole) -> IconName {
    match role {
        IconRole::Folder => IconName::Folder,
        IconRole::Image => IconName::Image,
        IconRole::Video => IconName::Video,
        IconRole::Audio => IconName::Music,
        IconRole::Archive => IconName::FileArchive,
        IconRole::Code => IconName::FileCode,
        IconRole::Document => IconName::FileText,
        IconRole::Executable => IconName::AppWindow,
        IconRole::Other => IconName::File,
    }
}

#[cfg(test)]
pub fn kind_icons() -> Vec<IconName> {
    IconRole::ALL.into_iter().map(role_icon).collect()
}

fn type_text(e: &Entry) -> String {
    match (e.is_folder(), e.extension().as_str()) {
        (true, _) => "File folder".into(),
        (false, "") => "File".into(),
        (false, ext) => format!("{} file", ext.to_uppercase()),
    }
}

fn size_text(e: &Entry) -> String {
    if e.is_folder() {
        String::new()
    } else {
        human_size(e.size)
    }
}

fn modified_text(e: &Entry) -> String {
    e.modified
        .map(|t| short_date_time(DateTime::<Local>::from(t)))
        .unwrap_or_default()
}

/// In search results the name is a path: the Name column shows its last part, Folder the rest.
fn cell_text(e: &Entry, col: usize, searching: bool) -> String {
    let path = Path::new(&e.name);
    match col {
        NAME if searching => path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
        FOLDER => path
            .parent()
            .map_or_else(String::new, |p| p.display().to_string()),
        NAME => e.name.clone(),
        MODIFIED => modified_text(e),
        TYPE => type_text(e),
        _ => size_text(e),
    }
}

impl TableDelegate for FolderRows {
    fn columns_count(&self, _: &App) -> usize {
        if self.searching {
            COLUMNS.len()
        } else {
            COLUMNS.len() - 1
        }
    }

    fn rows_count(&self, _: &App) -> usize {
        self.shown.len()
    }

    fn column(&self, col: usize, _: &App) -> Column {
        let (_, name) = COLUMNS[col];
        let width = match col {
            NAME => self.name_width,
            MODIFIED => tokens::COL_MODIFIED,
            TYPE => tokens::COL_TYPE,
            SIZE => tokens::COL_SIZE,
            _ => tokens::COL_FOLDER,
        };
        let column = Column::new(name, name)
            .width(width)
            .movable(false)
            .resizable(false);
        match col {
            NAME => column
                .min_width(tokens::COL_NAME_MIN)
                .max_width(tokens::COL_MAX),
            SIZE => column.text_right(),
            _ => column,
        }
    }

    // The table's own sort icon cycles through an unsorted state, so cairn draws its own arrow,
    // on the sorted column only.
    fn render_th(
        &mut self,
        col: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let (key, name) = COLUMNS[col];
        let sorted = col < FOLDER && key == self.key;
        let arrow = if self.ascending {
            IconName::ChevronUp
        } else {
            IconName::ChevronDown
        };
        h_flex()
            .id(("header", col))
            .w_full()
            .gap(tokens::SP_4)
            .items_center()
            .text_size(tokens::TEXT_CAPTION)
            .when(col == SIZE, |header| header.justify_end())
            .child(name)
            .when(sorted, |header| {
                header.child(Icon::new(arrow).size(tokens::SORT_ARROW))
            })
            .when(col < FOLDER, |header| {
                header.on_click(cx.listener(move |table, _, _, cx| {
                    table.delegate_mut().click_header(key);
                    table.refresh(cx);
                }))
            })
    }

    fn render_tr(
        &mut self,
        row: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> Stateful<Div> {
        let selected = self
            .shown
            .get(row)
            .is_some_and(|e| self.selected.contains(&e.name));
        let group = SharedString::from(format!("row-{row}"));
        // Hover and selection are one rounded layer inset from the list's edges; it sits behind the cells.
        let layer = div()
            .absolute()
            .top_0()
            .bottom_0()
            .left(tokens::SELECTION_INSET)
            .right(tokens::SELECTION_INSET)
            .rounded(tokens::RADIUS_CONTROL);
        let layer = if selected {
            layer.bg(cx.theme().list_active)
        } else {
            let hover = cx.theme().list_hover;
            layer.group_hover(group.clone(), move |style| style.bg(hover))
        };
        div()
            .id(("row", row))
            .group(group)
            .child(layer)
            .on_click(cx.listener(move |table, e: &ClickEvent, _, cx| {
                if e.click_count() == 2 {
                    cx.emit(TableEvent::DoubleClickedRow(row));
                } else {
                    let m = e.modifiers();
                    table
                        .delegate_mut()
                        .click_row(row, m.secondary(cx), m.shift);
                }
                cx.notify();
            }))
    }

    fn render_td(
        &mut self,
        row: usize,
        col: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let entry = &self.shown[row];
        let text = cell_text(entry, col, self.searching);
        if col != NAME {
            let color = cx.theme().muted_foreground;
            return div().truncate().text_color(color).child(text);
        }
        let role = role_of(entry);
        div().child(
            h_flex()
                .gap(tokens::SP_8)
                .items_center()
                .child(
                    if role == IconRole::Folder {
                        Icon::empty().path(crate::ui::assets::FOLDER_FILLED)
                    } else {
                        Icon::new(role_icon(role))
                    }
                    .small()
                    .text_color(role.color(cx.theme().is_dark())),
                )
                .child(div().min_w_0().truncate().child(text)),
        )
    }

    fn render_empty(
        &mut self,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let color = if self.unreadable.is_some() {
            cx.theme().danger
        } else {
            cx.theme().muted_foreground
        };
        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .gap(tokens::SP_8)
            .text_color(color)
            .child(Icon::new(IconName::Inbox).size(tokens::EMPTY_ICON))
            .child(div().child(self.empty_message().unwrap_or_default()))
    }

    fn cell_label(&self, row: usize, col: usize, _: &App) -> Option<SharedString> {
        Some(cell_text(self.shown.get(row)?, col, self.searching).into())
    }
}

#[cfg(test)]
mod tests {
    use super::{FolderRows, cell_text, kind_icons, name_width, role_of, size_text, type_text};
    use crate::model::entry::{Entry, Kind};
    use crate::model::sort::SortKey;
    use crate::ui::tokens::{self, IconRole};
    use gpui_kit::px;

    fn entry(name: &str, kind: Kind, size: u64, hidden: bool) -> Entry {
        Entry {
            name: name.into(),
            kind,
            size,
            modified: None,
            hidden,
        }
    }

    fn rows() -> FolderRows {
        let mut r = FolderRows::new();
        r.set_entries(vec![
            entry("file10", Kind::File, 30, false),
            entry("file2", Kind::File, 10, false),
            entry("secret", Kind::File, 20, true),
            entry("dir", Kind::Folder, 0, false),
        ]);
        r
    }

    #[test]
    fn hidden_items_are_off_by_default_and_toggle_on() {
        let mut r = rows();
        assert_eq!(r.names(), ["dir", "file2", "file10"]);
        r.set_show_hidden(true);
        assert_eq!(r.names(), ["dir", "file2", "file10", "secret"]);
    }

    #[test]
    fn header_click_sorts_then_reverses() {
        let mut r = rows();
        r.set_show_hidden(true);
        r.click_header(SortKey::Size);
        assert_eq!(r.names(), ["dir", "file2", "secret", "file10"]);
        r.click_header(SortKey::Size);
        assert_eq!(r.names(), ["dir", "file10", "secret", "file2"]);
        r.click_header(SortKey::Name);
        assert_eq!(r.names(), ["dir", "file2", "file10", "secret"]);
    }

    #[test]
    fn plain_ctrl_and_shift_clicks_select() {
        let mut r = rows();
        let names = |r: &FolderRows| {
            r.selected_entries()
                .into_iter()
                .map(|e| e.name)
                .collect::<Vec<_>>()
        };
        r.click_row(1, false, false);
        assert_eq!(names(&r), ["file2"]);
        r.click_row(2, true, false);
        assert_eq!(names(&r), ["file2", "file10"]);
        r.click_row(1, true, false);
        assert_eq!(names(&r), ["file10"]);
        r.click_row(0, false, false);
        r.click_row(2, false, true);
        assert_eq!(names(&r), ["dir", "file2", "file10"]);
        r.click_row(1, false, true);
        assert_eq!(names(&r), ["dir", "file2"]);
        r.select_all();
        assert_eq!(names(&r).len(), 3);
        r.click_row(99, false, false);
        assert_eq!(names(&r).len(), 3);
    }

    #[test]
    fn arrow_keys_move_the_cursor_and_shift_extends() {
        use super::Step;
        let mut r = rows();
        let names = |r: &FolderRows| {
            r.selected_entries()
                .into_iter()
                .map(|e| e.name)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            r.move_cursor(Step::By(1), false),
            Some(0),
            "Down with nothing selected starts at the top"
        );
        assert_eq!(names(&r), ["dir"]);
        r.move_cursor(Step::By(1), false);
        r.move_cursor(Step::By(5), false);
        assert_eq!(names(&r), ["file10"], "clamped at the last row");
        r.move_cursor(Step::By(-1), false);
        assert_eq!(names(&r), ["file2"]);
        r.move_cursor(Step::First, false);
        r.move_cursor(Step::By(1), true);
        r.move_cursor(Step::By(1), true);
        assert_eq!(names(&r), ["dir", "file2", "file10"]);
        r.move_cursor(Step::By(-1), true);
        assert_eq!(
            names(&r),
            ["dir", "file2"],
            "Shift keeps the anchor and shrinks back"
        );
        r.move_cursor(Step::Last, false);
        assert_eq!(names(&r), ["file10"]);
        r.clear_selection();
        assert_eq!(
            r.move_cursor(Step::By(-1), false),
            Some(2),
            "Up with nothing selected starts at the bottom"
        );
        let mut empty = FolderRows::new();
        assert_eq!(empty.move_cursor(Step::First, false), None);
    }

    fn many(n: usize) -> FolderRows {
        let mut r = FolderRows::new();
        r.set_entries(
            (0..n)
                .map(|i| entry(&format!("f{i:03}"), Kind::File, 1, false))
                .collect(),
        );
        r
    }

    fn picked(r: &FolderRows) -> Vec<String> {
        r.selected_entries().into_iter().map(|e| e.name).collect()
    }

    #[test]
    fn jumps_and_extends_reach_the_ends_of_a_long_folder() {
        use super::Step;
        let mut r = many(500);
        assert_eq!(r.move_cursor(Step::First, false), Some(0));
        assert_eq!(r.move_cursor(Step::Last, false), Some(499));
        assert_eq!(picked(&r), ["f499"]);
        r.move_cursor(Step::First, false);
        for _ in 0..39 {
            r.move_cursor(Step::By(1), false);
        }
        r.move_cursor(Step::First, true);
        let got = picked(&r);
        assert_eq!(
            (got.len(), got[0].as_str(), got[39].as_str()),
            (40, "f000", "f039")
        );
        r.move_cursor(Step::Last, true);
        assert_eq!(picked(&r).len(), 461, "the anchor stays on item 40");
    }

    #[test]
    fn select_one_and_toggle_follow_the_cursor() {
        use super::Step;
        let mut r = many(6);
        r.select_one();
        assert!(picked(&r).is_empty(), "no cursor yet");
        r.click_row(0, false, false);
        r.click_row(1, true, false);
        r.click_row(2, true, false);
        r.move_cursor(Step::By(1), false);
        r.click_row(0, false, false);
        r.click_row(1, true, false);
        r.click_row(2, true, false);
        r.click_row(3, true, false);
        r.select_one();
        assert_eq!(picked(&r), ["f003"]);
        r.toggle_selection();
        assert!(picked(&r).is_empty());
        r.toggle_selection();
        assert_eq!(picked(&r), ["f003"]);
        r.click_row(4, true, false);
        r.click_row(0, true, false);
        r.click_row(5, true, false);
        r.toggle_selection();
        assert_eq!(picked(&r), ["f000", "f003", "f004"], "others stay selected");
    }

    #[test]
    fn add_mode_moves_without_selecting_and_space_toggles() {
        use super::{Mode, Step};
        let mut r = many(6);
        assert_eq!(r.mode_label(), None);
        r.click_row(0, false, false);
        r.toggle_mode(Mode::Add);
        assert_eq!(r.mode_label(), Some("Add to selection"));
        r.move_cursor(Step::By(1), false);
        r.move_cursor(Step::By(1), false);
        assert_eq!(picked(&r), ["f000"], "moving leaves the selection alone");
        r.toggle_selection();
        assert_eq!(picked(&r), ["f000", "f002"]);
        r.move_cursor(Step::Last, false);
        r.toggle_selection();
        r.move_cursor(Step::By(-1), false);
        assert_eq!(picked(&r), ["f000", "f002", "f005"]);
        r.toggle_mode(Mode::Add);
        assert_eq!(r.mode_label(), None);
        assert_eq!(picked(&r), ["f000", "f002", "f005"], "the selection stays");
        r.toggle_mode(Mode::Add);
        assert!(r.end_mode());
        assert!(!r.end_mode());
        assert_eq!(picked(&r).len(), 3);
    }

    #[test]
    fn extend_mode_grows_from_the_anchor_until_it_ends() {
        use super::{Mode, Step};
        let mut r = many(8);
        r.click_row(1, false, false);
        r.toggle_mode(Mode::Extend);
        assert_eq!(r.mode_label(), Some("Extend selection"));
        for _ in 0..3 {
            r.move_cursor(Step::By(1), false);
        }
        assert_eq!(picked(&r), ["f001", "f002", "f003", "f004"]);
        r.toggle_mode(Mode::Extend);
        r.move_cursor(Step::By(1), false);
        assert_eq!(picked(&r), ["f005"], "after the mode a move selects one");
        r.toggle_mode(Mode::Extend);
        r.toggle_mode(Mode::Add);
        assert_eq!(
            r.mode_label(),
            Some("Add to selection"),
            "switching replaces the mode"
        );
        r.clear_selection();
        assert_eq!(r.mode_label(), None);
    }

    #[test]
    fn selection_survives_sort_and_drops_hidden_rows() {
        let mut r = rows();
        r.set_show_hidden(true);
        r.click_row(3, false, false);
        r.click_header(SortKey::Size);
        assert_eq!(r.selected_entries()[0].name, "secret");
        r.set_show_hidden(false);
        assert!(r.selected_entries().is_empty());
    }

    #[test]
    fn filter_narrows_the_folder_ignoring_case_and_clears() {
        let mut r = rows();
        r.set_filter("FILE");
        assert_eq!(r.names(), ["file2", "file10"]);
        r.set_filter("2");
        assert_eq!(r.names(), ["file2"]);
        r.set_filter("");
        assert_eq!(r.names(), ["dir", "file2", "file10"]);
    }

    #[test]
    fn search_results_replace_the_folder_and_ending_restores_it() {
        let mut r = rows();
        r.set_filter("zzz");
        r.start_search();
        assert!(r.names().is_empty());
        r.add_results(vec![entry("a\\b\\notes.md", Kind::File, 1, false)]);
        r.add_results(vec![entry("c.txt", Kind::File, 1, false)]);
        assert_eq!(
            r.names(),
            ["a\\b\\notes.md", "c.txt"],
            "the folder filter does not apply to results"
        );
        assert_eq!(cell_text(&r.shown[0], 0, true), "notes.md");
        assert_eq!(cell_text(&r.shown[0], 4, true), "a\\b");
        assert_eq!(cell_text(&r.shown[1], 4, true), "");
        r.end_search();
        assert!(
            r.names().is_empty(),
            "the filter applies to the folder again"
        );
        r.set_filter("");
        assert_eq!(r.names(), ["dir", "file2", "file10"]);
    }

    #[test]
    fn size_text_units() {
        let f = |n| size_text(&entry("a", Kind::File, n, false));
        assert_eq!(f(5), "5 B");
        assert_eq!(f(1536), "1.5 KB");
        assert_eq!(f(5 * 1024 * 1024 * 1024), "5.0 GB");
        assert_eq!(size_text(&entry("d", Kind::Folder, 0, false)), "");
    }

    #[test]
    fn type_text_cases() {
        assert_eq!(type_text(&entry("a.txt", Kind::File, 0, false)), "TXT file");
        assert_eq!(type_text(&entry("a", Kind::File, 0, false)), "File");
        assert_eq!(
            type_text(&entry("a", Kind::Folder, 0, false)),
            "File folder"
        );
    }

    #[test]
    fn kinds_come_from_the_extension() {
        let role = |n: &str, k| role_of(&entry(n, k, 0, false));
        assert_eq!(role("a", Kind::Folder), IconRole::Folder);
        assert_eq!(role("a.x", Kind::Folder), IconRole::Folder);
        assert_eq!(role("P.PNG", Kind::File), IconRole::Image);
        assert_eq!(role("a.mkv", Kind::File), IconRole::Video);
        assert_eq!(role("a.flac", Kind::File), IconRole::Audio);
        assert_eq!(role("a.tar.gz", Kind::File), IconRole::Archive);
        assert_eq!(role("main.rs", Kind::File), IconRole::Code);
        assert_eq!(role("a.pdf", Kind::File), IconRole::Document);
        assert_eq!(role("setup.exe", Kind::File), IconRole::Executable);
        assert_eq!(role("a.unknown", Kind::File), IconRole::Other);
        assert_eq!(role(".gitignore", Kind::File), IconRole::Other);
        assert_eq!(role("noext", Kind::File), IconRole::Other);
        assert_eq!(kind_icons().len(), IconRole::ALL.len());
    }

    #[test]
    fn modified_column_is_blank_without_a_date() {
        assert_eq!(cell_text(&entry("a", Kind::File, 1, false), 1, false), "");
    }

    #[test]
    fn empty_messages_say_why_the_list_is_blank() {
        let mut r = FolderRows::new();
        assert_eq!(r.empty_message().as_deref(), Some("This folder is empty"));
        r.set_entries(vec![entry("a.txt", Kind::File, 1, false)]);
        assert_eq!(r.empty_message(), None);
        r.set_filter("zzz");
        assert_eq!(
            r.empty_message().as_deref(),
            Some("No items match the filter")
        );
        r.set_filter("");
        r.start_search();
        assert_eq!(r.empty_message().as_deref(), Some("No results"));
        r.end_search();
        r.set_entries(Vec::new());
        r.set_unreadable(Some("Cannot open C:\\x: denied".into()));
        assert_eq!(
            r.empty_message().as_deref(),
            Some("Cannot open C:\\x: denied")
        );
        r.set_entries(Vec::new());
        assert_eq!(
            r.empty_message().as_deref(),
            Some("This folder is empty"),
            "a fresh listing clears the unreadable state"
        );
    }

    #[test]
    fn hidden_only_folder_is_empty_too() {
        let mut r = FolderRows::new();
        r.set_entries(vec![entry("secret", Kind::File, 1, true)]);
        assert_eq!(r.empty_message().as_deref(), Some("This folder is empty"));
    }

    #[test]
    fn name_width_follows_the_longest_name() {
        let wide = px(2000.);
        assert_eq!(name_width(0, wide), tokens::COL_NAME_MIN);
        assert_eq!(
            name_width(5, wide),
            tokens::COL_NAME_MIN,
            "short names: the minimum"
        );
        let mid = name_width(40, wide);
        assert!(mid > tokens::COL_NAME_MIN && mid < tokens::COL_NAME_MAX);
        assert_eq!(
            name_width(500, wide),
            tokens::COL_NAME_MAX,
            "very long names: the cap"
        );
        assert_eq!(
            name_width(500, px(300.)),
            px(300.),
            "a narrow window squeezes it"
        );
        assert_eq!(
            name_width(500, px(50.)),
            tokens::COL_NAME_MIN,
            "but never below the minimum"
        );
    }

    #[test]
    fn fit_uses_the_visible_names_and_the_search_columns() {
        let mut r = FolderRows::new();
        r.set_entries(vec![entry("a.txt", Kind::File, 1, false)]);
        r.fit(px(1600.));
        assert_eq!(r.name_width, tokens::COL_NAME_MIN);
        let long = "x".repeat(60) + ".txt";
        r.set_entries(vec![entry(&long, Kind::File, 1, false)]);
        assert!(r.fit(px(1600.)));
        assert_eq!(r.name_width, name_width(64, px(2000.)));
        assert!(!r.fit(px(1600.)), "same input changes nothing");
        r.fit(px(700.));
        assert_eq!(r.name_width, tokens::COL_NAME_MIN);
    }
}
