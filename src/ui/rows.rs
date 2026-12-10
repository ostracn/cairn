use crate::model::entry::Entry;
use crate::model::sort::{SortKey, sort_entries};
use chrono::{DateTime, Local};
use gpui_kit::component::table::{Column, TableDelegate, TableState};
use gpui_kit::*;

const COLUMNS: [(SortKey, &str, f32); 4] = [
    (SortKey::Name, "Name", 320.),
    (SortKey::Type, "Type", 120.),
    (SortKey::Size, "Size", 100.),
    (SortKey::Modified, "Modified", 160.),
];

/// The rows of one folder as the table shows them: hidden items filtered, then sorted.
pub struct FolderRows {
    all: Vec<Entry>,
    shown: Vec<Entry>,
    key: SortKey,
    ascending: bool,
    show_hidden: bool,
}

impl FolderRows {
    pub fn new() -> FolderRows {
        FolderRows { all: Vec::new(), shown: Vec::new(), key: SortKey::Name, ascending: true, show_hidden: false }
    }

    pub fn set_entries(&mut self, entries: Vec<Entry>) {
        self.all = entries;
        self.rebuild();
    }

    pub fn set_show_hidden(&mut self, show: bool) {
        self.show_hidden = show;
        self.rebuild();
    }

    /// A new column sorts ascending; the same column again reverses.
    pub fn click_header(&mut self, key: SortKey) {
        self.ascending = if key == self.key { !self.ascending } else { true };
        self.key = key;
        self.rebuild();
    }

    #[cfg(test)]
    pub fn names(&self) -> Vec<&str> {
        self.shown.iter().map(|e| e.name.as_str()).collect()
    }

    fn rebuild(&mut self) {
        self.shown = self.all.iter().filter(|e| self.show_hidden || !e.hidden).cloned().collect();
        sort_entries(&mut self.shown, self.key, self.ascending);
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
            return if unit == "bytes" { format!("{} bytes", e.size) } else { format!("{value:.1} {unit}") };
        }
        value /= 1024.0;
    }
    format!("{value:.1} TB")
}

fn modified_text(e: &Entry) -> String {
    match e.modified {
        Some(t) => DateTime::<Local>::from(t).format("%Y-%m-%d %H:%M").to_string(),
        None => String::new(),
    }
}

fn cell_text(e: &Entry, col: usize) -> String {
    match col {
        0 => e.name.clone(),
        1 => type_text(e),
        2 => size_text(e),
        _ => modified_text(e),
    }
}

impl TableDelegate for FolderRows {
    fn columns_count(&self, _: &App) -> usize {
        COLUMNS.len()
    }

    fn rows_count(&self, _: &App) -> usize {
        self.shown.len()
    }

    fn column(&self, col: usize, _: &App) -> Column {
        let (_, name, width) = COLUMNS[col];
        let column = Column::new(name, name).width(px(width)).movable(false);
        if col == 2 { column.text_right() } else { column }
    }

    // The table's own sort icon cycles through an unsorted state, so cairn draws its own arrow.
    fn render_th(&mut self, col: usize, _: &mut Window, cx: &mut Context<TableState<Self>>) -> impl IntoElement {
        let (key, name, _) = COLUMNS[col];
        let arrow = match (key == self.key, self.ascending) {
            (false, _) => "",
            (true, true) => " ▲",
            (true, false) => " ▼",
        };
        div()
            .id(("header", col))
            .w_full()
            .child(format!("{name}{arrow}"))
            .on_click(cx.listener(move |table, _, _, cx| {
                table.delegate_mut().click_header(key);
                table.refresh(cx);
            }))
    }

    fn render_td(&mut self, row: usize, col: usize, _: &mut Window, _: &mut Context<TableState<Self>>) -> impl IntoElement {
        div().child(cell_text(&self.shown[row], col))
    }

    fn cell_label(&self, row: usize, col: usize, _: &App) -> Option<SharedString> {
        Some(cell_text(self.shown.get(row)?, col).into())
    }
}

#[cfg(test)]
mod tests {
    use super::{FolderRows, size_text, type_text};
    use crate::model::entry::{Entry, Kind};
    use crate::model::sort::SortKey;

    fn entry(name: &str, kind: Kind, size: u64, hidden: bool) -> Entry {
        Entry { name: name.into(), kind, size, modified: None, hidden }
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
