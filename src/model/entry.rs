use std::time::SystemTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Folder,
    File,
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub name: String,
    pub kind: Kind,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub hidden: bool,
}

impl Entry {
    pub fn is_folder(&self) -> bool {
        self.kind == Kind::Folder
    }

    /// Lower-case extension without the dot; empty for folders and names without one.
    pub fn extension(&self) -> String {
        if self.is_folder() {
            return String::new();
        }
        match self.name.rfind('.') {
            Some(i) if i > 0 => self.name[i + 1..].to_lowercase(),
            _ => String::new(),
        }
    }
}

/// A size as people read it: "512 B", "1.5 KB", "2.4 MB".
pub fn human_size(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64 / 1024.0;
    for unit in ["KB", "MB", "GB"] {
        if value < 1024.0 {
            return format!("{value:.1} {unit}");
        }
        value /= 1024.0;
    }
    format!("{value:.1} TB")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn human_sizes() {
        assert_eq!(human_size(0), "0 B");
        assert_eq!(human_size(1023), "1023 B");
        assert_eq!(human_size(1024), "1.0 KB");
        assert_eq!(human_size(1536), "1.5 KB");
        assert_eq!(human_size(2_516_582), "2.4 MB");
        assert_eq!(human_size(5 * 1024 * 1024 * 1024), "5.0 GB");
        assert_eq!(human_size(3 * 1024 * 1024 * 1024 * 1024), "3.0 TB");
        assert!(human_size(u64::MAX).ends_with("TB"));
    }

    fn file(name: &str) -> Entry {
        Entry {
            name: name.into(),
            kind: Kind::File,
            size: 0,
            modified: None,
            hidden: false,
        }
    }

    #[test]
    fn extension_cases() {
        assert_eq!(file("a.TXT").extension(), "txt");
        assert_eq!(file("a.tar.gz").extension(), "gz");
        assert_eq!(file("noext").extension(), "");
        assert_eq!(file(".gitignore").extension(), "");
        let mut dir = file("x.d");
        dir.kind = Kind::Folder;
        assert_eq!(dir.extension(), "");
    }
}
