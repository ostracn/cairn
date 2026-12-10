use std::fmt;

#[derive(Debug, PartialEq, Eq)]
pub enum NameError {
    Empty,
    BadChar(char),
    TrailingDotOrSpace,
    Reserved(String),
    TooLong,
}

impl fmt::Display for NameError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            NameError::Empty => write!(f, "The name cannot be empty."),
            NameError::BadChar(c) if c.is_control() => {
                write!(f, "A name cannot contain a control character.")
            }
            NameError::BadChar(c) => write!(f, "A name cannot contain {c}"),
            NameError::TooLong => write!(f, "A name cannot be longer than 255 characters."),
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
    if let Some(c) = name
        .chars()
        .find(|c| BAD_CHARS.contains(c) || c.is_control())
    {
        return Err(NameError::BadChar(c));
    }
    if name.encode_utf16().count() > 255 {
        return Err(NameError::TooLong);
    }
    if name.ends_with('.') || name.ends_with(' ') {
        return Err(NameError::TrailingDotOrSpace);
    }
    // Windows treats "CON.txt" and "con.tar.gz" as the device too.
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    if is_reserved(&stem) {
        return Err(NameError::Reserved(stem));
    }
    Ok(())
}

fn is_reserved(stem: &str) -> bool {
    if matches!(stem, "CON" | "PRN" | "AUX" | "NUL") {
        return true;
    }
    let digit = stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"));
    // Windows also reserves the superscript digits (COM¹, LPT²).
    matches!(digit, Some(d) if d.chars().count() == 1 && d.chars().all(|c| matches!(c, '1'..='9' | '\u{b9}' | '\u{b2}' | '\u{b3}')))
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
        for n in [
            "a",
            "report.txt",
            "con1",
            "COM10",
            "my.file.name",
            "CONSOLE",
            ".gitignore",
        ] {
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
        for n in [
            "CON",
            "con",
            "PRN",
            "Aux",
            "NUL",
            "COM1",
            "com9",
            "LPT1",
            "lpt9",
            "nul.txt",
            "COM3.tar.gz",
        ] {
            assert!(matches!(validate(n), Err(NameError::Reserved(_))), "{n}");
        }
        assert!(validate("COM0").is_ok());
    }

    #[test]
    fn rejects_control_chars_readably() {
        assert_eq!(validate("a\u{7f}b"), Err(NameError::BadChar('\u{7f}')));
        assert_eq!(
            validate("a\0b").unwrap_err().to_string(),
            "A name cannot contain a control character."
        );
    }

    #[test]
    fn rejects_superscript_device_names() {
        for n in [
            "COM\u{b9}",
            "com\u{b2}.txt",
            "LPT\u{b3}",
            "lpt\u{b9}.tar.gz",
        ] {
            assert!(matches!(validate(n), Err(NameError::Reserved(_))), "{n}");
        }
        for n in ["COM0", "COM10", "COM\u{b9}0", "LPT00"] {
            assert!(validate(n).is_ok(), "{n}");
        }
    }

    #[test]
    fn length_counts_utf16_units() {
        assert_eq!(validate(&"a".repeat(255)), Ok(()));
        assert_eq!(validate(&"a".repeat(256)), Err(NameError::TooLong));
        assert_eq!(
            validate(&format!("{}\u{1F600}", "a".repeat(254))),
            Err(NameError::TooLong)
        );
        assert_eq!(validate(&format!("{}\u{1F600}", "a".repeat(253))), Ok(()));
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
