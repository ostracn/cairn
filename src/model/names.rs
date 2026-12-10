use std::fmt;

#[derive(Debug, PartialEq, Eq)]
pub enum NameError {
    Empty,
    BadChar(char),
    TrailingDotOrSpace,
    Reserved(String),
}

impl fmt::Display for NameError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            NameError::Empty => write!(f, "The name cannot be empty."),
            NameError::BadChar(c) => write!(f, "A name cannot contain {c}"),
            NameError::TrailingDotOrSpace => write!(f, "A name cannot end with a dot or a space."),
            NameError::Reserved(n) => write!(f, "{n} is a reserved name in Windows."),
        }
    }
}

const BAD_CHARS: [char; 9] = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

pub fn validate(name: &str) -> Result<(), NameError> {
    if name.is_empty() {
        return Err(NameError::Empty);
    }
    if let Some(c) = name.chars().find(|c| BAD_CHARS.contains(c)) {
        return Err(NameError::BadChar(c));
    }
    if name.ends_with('.') || name.ends_with(' ') {
        return Err(NameError::TrailingDotOrSpace);
    }
    // Windows treats "CON.txt" and "con.tar.gz" as the device too.
    let stem = name.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    if is_reserved(&stem) {
        return Err(NameError::Reserved(stem));
    }
    Ok(())
}

fn is_reserved(stem: &str) -> bool {
    if matches!(stem, "CON" | "PRN" | "AUX" | "NUL") {
        return true;
    }
    let digit = stem.strip_prefix("COM").or_else(|| stem.strip_prefix("LPT"));
    matches!(digit, Some(d) if d.len() == 1 && matches!(d.as_bytes()[0], b'1'..=b'9'))
}

/// "New folder", else "New folder (2)", "(3)" ... first one not in `existing` (case-insensitive).
pub fn next_new_folder_name(existing: &[String]) -> String {
    let taken = |n: &str| existing.iter().any(|e| e.eq_ignore_ascii_case(n));
    let base = "New folder";
    if !taken(base) {
        return base.to_string();
    }
    (2..)
        .map(|n| format!("{base} ({n})"))
        .find(|n| !taken(n))
        .expect("an unbounded range always yields a free name")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_normal_names() {
        for n in ["a", "report.txt", "con1", "COM10", "my.file.name", "CONSOLE", ".gitignore"] {
            assert_eq!(validate(n), Ok(()), "{n}");
        }
    }

    #[test]
    fn rejects_empty_and_bad_chars() {
        assert_eq!(validate(""), Err(NameError::Empty));
        for c in BAD_CHARS {
            assert_eq!(validate(&format!("a{c}b")), Err(NameError::BadChar(c)));
        }
    }

    #[test]
    fn rejects_trailing_dot_or_space() {
        assert_eq!(validate("a."), Err(NameError::TrailingDotOrSpace));
        assert_eq!(validate("a "), Err(NameError::TrailingDotOrSpace));
    }

    #[test]
    fn rejects_reserved_with_or_without_extension() {
        for n in ["CON", "con", "PRN", "Aux", "NUL", "COM1", "com9", "LPT1", "lpt9", "nul.txt", "COM3.tar.gz"] {
            assert!(matches!(validate(n), Err(NameError::Reserved(_))), "{n}");
        }
        assert!(validate("COM0").is_ok());
    }

    #[test]
    fn new_folder_numbering() {
        let v = |xs: &[&str]| xs.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(next_new_folder_name(&[]), "New folder");
        assert_eq!(next_new_folder_name(&v(&["New folder"])), "New folder (2)");
        assert_eq!(
            next_new_folder_name(&v(&["new folder", "New folder (2)"])),
            "New folder (3)"
        );
        assert_eq!(next_new_folder_name(&v(&["New folder (2)"])), "New folder");
    }
}
