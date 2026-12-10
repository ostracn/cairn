use super::entry::Entry;
use super::listing::entry_from;
use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;

const ATTR_REPARSE_POINT: u32 = 0x400;

pub enum Found {
    /// The entry's name is its path below the search root, so the same name opens it from there.
    Hit(Entry),
    /// Always the last message, also after a cancel; carries how many folders could not be read.
    Done { skipped: usize },
}

/// Walks every folder below `root` and sends each entry whose name contains `query` (ignoring
/// case). Stops when `cancel` is set or the receiver is gone.
pub fn search(root: &Path, query: &str, cancel: &AtomicBool, tx: &Sender<Found>) {
    let query = query.to_lowercase();
    let mut skipped = 0;
    let mut pending: Vec<PathBuf> = vec![PathBuf::new()];
    'walk: while let Some(relative) = pending.pop() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let Ok(items) = fs::read_dir(root.join(&relative)) else {
            skipped += 1;
            continue;
        };
        for item in items.flatten() {
            if cancel.load(Ordering::Relaxed) {
                break 'walk;
            }
            // Not following the metadata of a link is what keeps junction loops finite.
            let Ok(meta) = item.metadata() else { continue };
            let name = item.file_name().to_string_lossy().into_owned();
            let path = relative.join(&name);
            if meta.is_dir() && meta.file_attributes() & ATTR_REPARSE_POINT == 0 {
                pending.push(path.clone());
            }
            if name.to_lowercase().contains(&query) {
                let entry = entry_from(path.to_string_lossy().into_owned(), &meta);
                if tx.send(Found::Hit(entry)).is_err() {
                    return;
                }
            }
        }
    }
    let _ = tx.send(Found::Done { skipped });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::listing::tests::TempDir;
    use std::process::Command;
    use std::sync::mpsc;

    fn run(root: &Path, query: &str, cancel: &AtomicBool) -> (Vec<String>, usize) {
        let (tx, rx) = mpsc::channel();
        search(root, query, cancel, &tx);
        drop(tx);
        let (mut hits, mut skipped) = (Vec::new(), 0);
        for found in rx {
            match found {
                Found::Hit(e) => hits.push(e.name),
                Found::Done { skipped: n } => skipped = n,
            }
        }
        hits.sort();
        (hits, skipped)
    }

    fn quiet(cmd: &mut Command) {
        assert!(cmd.output().unwrap().status.success());
    }

    #[test]
    fn finds_nested_matches_ignoring_case() {
        let t = TempDir::new("search-nested");
        fs::create_dir_all(t.0.join("a").join("b").join("c")).unwrap();
        fs::write(t.0.join("a").join("b").join("c").join("Notes.md"), b"x").unwrap();
        fs::write(t.0.join("a").join("other.txt"), b"x").unwrap();
        fs::write(t.0.join("a").join("b").join("my-notes"), b"x").unwrap();
        let (hits, skipped) = run(&t.0, "NOTES", &AtomicBool::new(false));
        assert_eq!(hits, ["a\\b\\c\\Notes.md", "a\\b\\my-notes"]);
        assert_eq!(skipped, 0);
    }

    #[test]
    fn matches_folders_too_and_nothing_for_no_match() {
        let t = TempDir::new("search-folders");
        fs::create_dir_all(t.0.join("photos").join("2020")).unwrap();
        assert_eq!(run(&t.0, "phot", &AtomicBool::new(false)).0, ["photos"]);
        assert!(run(&t.0, "zzz", &AtomicBool::new(false)).0.is_empty());
    }

    #[test]
    fn junction_loop_lists_each_real_file_once() {
        let t = TempDir::new("search-loop");
        fs::create_dir(t.0.join("sub")).unwrap();
        fs::write(t.0.join("sub").join("real.txt"), b"x").unwrap();
        // A junction inside sub that points back at the search root.
        quiet(
            Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(t.0.join("sub").join("loop"))
                .arg(&t.0),
        );
        let (hits, skipped) = run(&t.0, "real", &AtomicBool::new(false));
        assert_eq!(hits, ["sub\\real.txt"]);
        assert_eq!(skipped, 0);
        // The junction itself is still a result when its name matches; it is just not entered.
        assert_eq!(run(&t.0, "loop", &AtomicBool::new(false)).0, ["sub\\loop"]);
    }

    #[test]
    fn unreadable_folder_is_counted_and_the_rest_is_searched() {
        let t = TempDir::new("search-denied");
        let locked = t.0.join("locked");
        fs::create_dir(&locked).unwrap();
        fs::write(locked.join("hidden-match.txt"), b"x").unwrap();
        fs::write(t.0.join("match.txt"), b"x").unwrap();
        // Deny "list folder" to Everyone (S-1-1-0); the owner can still lift it afterwards.
        quiet(
            Command::new("icacls")
                .arg(&locked)
                .args(["/deny", "*S-1-1-0:(RD)"]),
        );
        let (hits, skipped) = run(&t.0, "match", &AtomicBool::new(false));
        quiet(
            Command::new("icacls")
                .arg(&locked)
                .args(["/remove:d", "*S-1-1-0"]),
        );
        assert_eq!(hits, ["match.txt"]);
        assert_eq!(skipped, 1);
    }

    #[test]
    fn cancel_stops_before_any_result_but_still_reports_done() {
        let t = TempDir::new("search-cancel");
        fs::write(t.0.join("a.txt"), b"x").unwrap();
        let (hits, skipped) = run(&t.0, "a", &AtomicBool::new(true));
        assert!(hits.is_empty());
        assert_eq!(skipped, 0);
    }

    #[test]
    fn a_dropped_receiver_stops_the_walk() {
        let t = TempDir::new("search-dropped");
        fs::write(t.0.join("a.txt"), b"x").unwrap();
        let (tx, rx) = mpsc::channel();
        drop(rx);
        search(&t.0, "a", &AtomicBool::new(false), &tx);
    }
}
