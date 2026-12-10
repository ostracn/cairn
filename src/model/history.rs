use std::path::{Path, PathBuf};

pub struct History {
    back: Vec<PathBuf>,
    current: PathBuf,
    forward: Vec<PathBuf>,
}

impl History {
    pub fn new(start: PathBuf) -> History {
        History {
            back: Vec::new(),
            current: start,
            forward: Vec::new(),
        }
    }

    pub fn current(&self) -> &Path {
        &self.current
    }

    pub fn can_back(&self) -> bool {
        !self.back.is_empty()
    }

    pub fn can_forward(&self) -> bool {
        !self.forward.is_empty()
    }

    // Targets are peeked so the UI can load a folder first and move only if it opens.
    pub fn back_target(&self) -> Option<&Path> {
        self.back.last().map(PathBuf::as_path)
    }

    pub fn forward_target(&self) -> Option<&Path> {
        self.forward.last().map(PathBuf::as_path)
    }

    pub fn up_target(&self) -> Option<&Path> {
        self.current.parent()
    }

    /// Opening a new folder drops the forward list, like a browser.
    pub fn visit(&mut self, path: PathBuf) {
        let old = std::mem::replace(&mut self.current, path);
        self.back.push(old);
        self.forward.clear();
    }

    pub fn back(&mut self) -> Option<&Path> {
        let prev = self.back.pop()?;
        self.forward
            .push(std::mem::replace(&mut self.current, prev));
        Some(&self.current)
    }

    pub fn forward(&mut self) -> Option<&Path> {
        let next = self.forward.pop()?;
        self.back.push(std::mem::replace(&mut self.current, next));
        Some(&self.current)
    }

    /// None at a drive root, which has no parent.
    pub fn up(&mut self) -> Option<&Path> {
        let parent = self.current.parent()?.to_path_buf();
        self.visit(parent);
        Some(&self.current)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> PathBuf {
        PathBuf::from(s)
    }

    #[test]
    fn back_and_forward() {
        let mut h = History::new(p("C:\\a"));
        h.visit(p("C:\\b"));
        assert_eq!(h.back(), Some(Path::new("C:\\a")));
        assert_eq!(h.forward(), Some(Path::new("C:\\b")));
        assert_eq!(h.forward(), None);
    }

    #[test]
    fn back_at_start_does_nothing() {
        let mut h = History::new(p("C:\\a"));
        assert!(!h.can_back());
        assert_eq!(h.back(), None);
        assert_eq!(h.current(), Path::new("C:\\a"));
    }

    #[test]
    fn new_visit_clears_forward() {
        let mut h = History::new(p("C:\\a"));
        h.visit(p("C:\\b"));
        h.back();
        assert!(h.can_forward());
        h.visit(p("C:\\c"));
        assert!(!h.can_forward());
        assert_eq!(h.back(), Some(Path::new("C:\\a")));
    }

    #[test]
    fn targets_match_moves_without_moving() {
        let mut h = History::new(p("C:\\a\\b"));
        assert_eq!(h.up_target(), Some(Path::new("C:\\a")));
        assert_eq!(h.back_target(), None);
        h.visit(p("C:\\c"));
        assert_eq!(h.back_target(), Some(Path::new("C:\\a\\b")));
        assert_eq!(h.current(), Path::new("C:\\c"));
        h.back();
        assert_eq!(h.forward_target(), Some(Path::new("C:\\c")));
    }

    #[test]
    fn up_goes_to_parent_and_is_undoable() {
        let mut h = History::new(p("C:\\a\\b"));
        assert_eq!(h.up(), Some(Path::new("C:\\a")));
        assert_eq!(h.up(), Some(Path::new("C:\\")));
        assert_eq!(h.up(), None);
        assert_eq!(h.back(), Some(Path::new("C:\\a")));
    }
}
