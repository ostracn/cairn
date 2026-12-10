use super::entry::Entry;
use std::cmp::Ordering;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    Name,
    Type,
    Size,
    Modified,
}

/// Folders always come first; the direction only reorders within each group.
pub fn sort_entries(entries: &mut [Entry], key: SortKey, ascending: bool) {
    entries.sort_by(|a, b| {
        b.is_folder().cmp(&a.is_folder()).then_with(|| {
            let by_key = match key {
                SortKey::Name => Ordering::Equal,
                SortKey::Type => a.extension().cmp(&b.extension()),
                SortKey::Size => a.size.cmp(&b.size),
                SortKey::Modified => a.modified.cmp(&b.modified),
            };
            let by_key = if ascending { by_key } else { by_key.reverse() };
            // Ties fall back to name, in the chosen direction for the Name key only.
            let by_name = natural_cmp(&a.name, &b.name);
            let by_name = if key == SortKey::Name && !ascending {
                by_name.reverse()
            } else {
                by_name
            };
            by_key.then(by_name)
        })
    });
}

/// Case-insensitive compare where digit runs compare as numbers ("file2" < "file10").
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let mut a = a.chars().peekable();
    let mut b = b.chars().peekable();
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let na = take_digits(&mut a);
                let nb = take_digits(&mut b);
                let (ta, tb) = (na.trim_start_matches('0'), nb.trim_start_matches('0'));
                let order = ta.len().cmp(&tb.len()).then_with(|| ta.cmp(tb));
                if order != Ordering::Equal {
                    return order;
                }
            }
            (Some(x), Some(y)) => {
                let order = x.to_lowercase().cmp(y.to_lowercase());
                if order != Ordering::Equal {
                    return order;
                }
                a.next();
                b.next();
            }
        }
    }
}

fn take_digits(it: &mut std::iter::Peekable<std::str::Chars>) -> String {
    let mut s = String::new();
    while let Some(c) = it.peek().copied().filter(char::is_ascii_digit) {
        s.push(c);
        it.next();
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::entry::Kind;
    use std::time::{Duration, UNIX_EPOCH};

    fn e(name: &str, kind: Kind, size: u64, secs: u64) -> Entry {
        Entry {
            name: name.into(),
            kind,
            size,
            modified: Some(UNIX_EPOCH + Duration::from_secs(secs)),
            hidden: false,
        }
    }

    fn names(v: &[Entry]) -> Vec<&str> {
        v.iter().map(|x| x.name.as_str()).collect()
    }

    #[test]
    fn natural_names() {
        let mut v = vec![
            e("file10", Kind::File, 0, 0),
            e("File2", Kind::File, 0, 0),
            e("file1", Kind::File, 0, 0),
        ];
        sort_entries(&mut v, SortKey::Name, true);
        assert_eq!(names(&v), ["file1", "File2", "file10"]);
        sort_entries(&mut v, SortKey::Name, false);
        assert_eq!(names(&v), ["file10", "File2", "file1"]);
    }

    #[test]
    fn natural_cmp_edges() {
        assert_eq!(natural_cmp("a", "A"), Ordering::Equal);
        assert_eq!(natural_cmp("a01", "a1"), Ordering::Equal);
        assert_eq!(natural_cmp("a", "ab"), Ordering::Less);
        assert_eq!(natural_cmp("a9", "a10"), Ordering::Less);
        assert_eq!(natural_cmp("", "a"), Ordering::Less);
    }

    #[test]
    fn folders_first_in_both_directions() {
        let mut v = vec![
            e("b.txt", Kind::File, 5, 0),
            e("zdir", Kind::Folder, 0, 0),
            e("a.txt", Kind::File, 1, 0),
        ];
        sort_entries(&mut v, SortKey::Size, true);
        assert_eq!(names(&v), ["zdir", "a.txt", "b.txt"]);
        sort_entries(&mut v, SortKey::Size, false);
        assert_eq!(names(&v), ["zdir", "b.txt", "a.txt"]);
    }

    #[test]
    fn type_and_modified_with_ties_by_name() {
        let mut v = vec![
            e("b.txt", Kind::File, 0, 20),
            e("a.zip", Kind::File, 0, 10),
            e("a.txt", Kind::File, 0, 20),
        ];
        sort_entries(&mut v, SortKey::Type, true);
        assert_eq!(names(&v), ["a.txt", "b.txt", "a.zip"]);
        sort_entries(&mut v, SortKey::Modified, true);
        assert_eq!(names(&v), ["a.zip", "a.txt", "b.txt"]);
        sort_entries(&mut v, SortKey::Modified, false);
        assert_eq!(names(&v), ["a.txt", "b.txt", "a.zip"]);
    }
}
