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

#[cfg(test)]
mod tests {
    use super::*;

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
