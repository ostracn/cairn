//! The status bar text, built from plain numbers so it can be tested without a window.

use crate::model::entry::human_size;

/// "12 items", then "3 selected, 4.5 MB" when something is selected, then the mode label if any.
pub fn status_text(
    items: usize,
    selected: usize,
    selected_bytes: u64,
    mode: Option<&str>,
) -> String {
    let mut text = format!("{items} {}", if items == 1 { "item" } else { "items" });
    if selected > 0 {
        text.push_str(&format!(
            "  |  {selected} selected, {}",
            human_size(selected_bytes)
        ));
    }
    if let Some(mode) = mode {
        text.push_str(&format!("  |  {mode}"));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::status_text;

    #[test]
    fn counts_and_plurals() {
        assert_eq!(status_text(0, 0, 0, None), "0 items");
        assert_eq!(status_text(1, 0, 0, None), "1 item");
        assert_eq!(status_text(12, 0, 0, None), "12 items");
    }

    #[test]
    fn selection_shows_count_and_size() {
        assert_eq!(
            status_text(500, 3, 1536, None),
            "500 items  |  3 selected, 1.5 KB"
        );
        assert_eq!(status_text(2, 2, 0, None), "2 items  |  2 selected, 0 B");
    }

    #[test]
    fn mode_label_goes_last() {
        assert_eq!(status_text(5, 0, 0, Some("Add")), "5 items  |  Add");
        assert_eq!(
            status_text(5, 1, 1024, Some("Extend")),
            "5 items  |  1 selected, 1.0 KB  |  Extend"
        );
    }
}
