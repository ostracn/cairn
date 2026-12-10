use crate::model::entry::Entry;
use crate::model::sort::{SortKey, sort_entries};
use chrono::{DateTime, Local};
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _, h_flex,
    table::{Column, TableDelegate, TableEvent, TableState},
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::HashSet;
use std::path::Path;

const COLUMNS: [(SortKey, &str, f32); 5] = [
    (SortKey::Name, "Name", 320.),
    (SortKey::Type, "Type", 120.),
    (SortKey::Size, "Size", 100.),
    (SortKey::Modified, "Modified", 160.),
    // Only shown for search results; the sort key is unused because this header does not sort.
    (SortKey::Name, "Folder", 300.),
];

// Explorer's folder yellow and a neutral grey; they read well on light and dark.
const FOLDER_COLOR: u32 = 0xE8B03A;
const FILE_COLOR: u32 = 0x8A8A8A;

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
        }
    }

    pub fn set_entries(&mut self, entries: Vec<Entry>) {
        self.all = entries;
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

    pub fn entry(&self, row: usize) -> Option<&Entry> {
        self.shown.get(row)
    }

    pub fn clear_selection(&mut self) {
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
        let current = [&self.cursor, &self.anchor]
            .into_iter()
            .flatten()
            .find_map(|n| self.shown.iter().position(|e| &e.name == n));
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
        self.click_row(row, false, extend);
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

fn type_text(e: &Entry) -> String {
    match (e.is_folder(), e.extension().as_str()) {
        (true, _) => "Folder".into(),
        (false, "") => "File".into(),
        (false, ext) => format!("{} file", ext.to_uppercase()),
    }
}

fn size_text(e: &Entry) -> String {
    if e.is_folder() {
        return String::new();
    }
    let mut value = e.size as f64;
    for unit in ["bytes", "KB", "MB", "GB"] {
        if value < 1024.0 {
            return if unit == "bytes" {
                format!("{} bytes", e.size)
            } else {
                format!("{value:.1} {unit}")
            };
        }
        value /= 1024.0;
    }
    format!("{value:.1} TB")
}

fn modified_text(e: &Entry) -> String {
    match e.modified {
        Some(t) => DateTime::<Local>::from(t)
            .format("%Y-%m-%d %H:%M")
            .to_string(),
        None => String::new(),
    }
}

/// In search results the name is a path: the Name column shows its last part, Folder the rest.
fn cell_text(e: &Entry, col: usize, searching: bool) -> String {
    let path = Path::new(&e.name);
    match col {
        0 if searching => path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
        4 => path
            .parent()
            .map_or_else(String::new, |p| p.display().to_string()),
        0 => e.name.clone(),
        1 => type_text(e),
        2 => size_text(e),
        _ => modified_text(e),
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
        let (_, name, width) = COLUMNS[col];
        let column = Column::new(name, name).width(px(width)).movable(false);
        if col == 2 {
            column.text_right()
        } else {
            column
        }
    }

    // The table's own sort icon cycles through an unsorted state, so cairn draws its own arrow.
    fn render_th(
        &mut self,
        col: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let (key, name, _) = COLUMNS[col];
        let arrow = match (col < 4 && key == self.key, self.ascending) {
            (false, _) => "",
            (true, true) => " ▲",
            (true, false) => " ▼",
        };
        div()
            .id(("header", col))
            .w_full()
            .child(format!("{name}{arrow}"))
            .when(col < 4, |header| {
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
        // The table puts the hover colour (table_hover in the theme) on every row itself.
        div()
            .id(("row", row))
            .when(selected, |d| d.bg(cx.theme().list_active))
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
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let entry = &self.shown[row];
        let text = cell_text(entry, col, self.searching);
        if col != 0 {
            return div().child(text);
        }
        let (icon, color) = if entry.is_folder() {
            (IconName::Folder, FOLDER_COLOR)
        } else {
            (IconName::File, FILE_COLOR)
        };
        div().child(
            h_flex()
                .gap_2()
                .items_center()
                .child(Icon::new(icon).small().text_color(rgb(color)))
                .child(text),
        )
    }

    fn cell_label(&self, row: usize, col: usize, _: &App) -> Option<SharedString> {
        Some(cell_text(self.shown.get(row)?, col, self.searching).into())
    }
}

#[cfg(test)]
mod tests {
    use super::{FolderRows, cell_text, size_text, type_text};
    use crate::model::entry::{Entry, Kind};
    use crate::model::sort::SortKey;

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
        assert_eq!(f(5), "5 bytes");
        assert_eq!(f(1536), "1.5 KB");
        assert_eq!(f(5 * 1024 * 1024 * 1024), "5.0 GB");
        assert_eq!(size_text(&entry("d", Kind::Folder, 0, false)), "");
    }

    #[test]
    fn type_text_cases() {
        assert_eq!(type_text(&entry("a.txt", Kind::File, 0, false)), "TXT file");
        assert_eq!(type_text(&entry("a", Kind::File, 0, false)), "File");
        assert_eq!(type_text(&entry("a", Kind::Folder, 0, false)), "Folder");
    }
}
