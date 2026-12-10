use super::entry::{Entry, Kind};
use std::fs;
use std::io;
use std::os::windows::fs::MetadataExt;
use std::path::Path;

const ATTR_HIDDEN: u32 = 0x2;
const ATTR_SYSTEM: u32 = 0x4;

/// Reads one folder. Fails if the folder itself cannot be read; entries
/// that vanish or deny access mid-read are skipped.
pub fn read_folder(path: &Path) -> io::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    for item in fs::read_dir(path)? {
        let Ok(item) = item else { continue };
        let Ok(mut meta) = item.metadata() else {
            continue;
        };
        // A link to a folder should look like a folder.
        if meta.is_symlink()
            && let Ok(target) = fs::metadata(item.path())
        {
            meta = target;
        }
        entries.push(entry_from(
            item.file_name().to_string_lossy().into_owned(),
            &meta,
        ));
    }
    Ok(entries)
}

pub fn entry_from(name: String, meta: &fs::Metadata) -> Entry {
    let kind = if meta.is_dir() {
        Kind::Folder
    } else {
        Kind::File
    };
    Entry {
        name,
        kind,
        size: if kind == Kind::File { meta.len() } else { 0 },
        modified: meta.modified().ok(),
        hidden: meta.file_attributes() & (ATTR_HIDDEN | ATTR_SYSTEM) != 0,
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::process;

    pub struct TempDir(pub PathBuf);

    impl TempDir {
        pub fn new(tag: &str) -> TempDir {
            let dir = std::env::temp_dir().join(format!("cairn-{tag}-{}", process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            TempDir(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn lists_files_folders_and_hidden() {
        let t = TempDir::new("listing");
        fs::write(t.0.join("a.txt"), b"hello").unwrap();
        fs::create_dir(t.0.join("sub")).unwrap();
        fs::write(t.0.join("secret.txt"), b"x").unwrap();
        let status = process::Command::new("attrib")
            .arg("+h")
            .arg(t.0.join("secret.txt"))
            .status()
            .unwrap();
        assert!(status.success());

        let mut got = read_folder(&t.0).unwrap();
        got.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(got.len(), 3);
        assert_eq!(got[0].name, "a.txt");
        assert_eq!(got[0].kind, Kind::File);
        assert_eq!(got[0].size, 5);
        assert!(got[0].modified.is_some());
        assert!(!got[0].hidden);
        assert_eq!(got[1].name, "secret.txt");
        assert!(got[1].hidden);
        assert_eq!(got[2].name, "sub");
        assert_eq!(got[2].kind, Kind::Folder);
        assert_eq!(got[2].size, 0);
    }

    #[test]
    fn empty_folder_is_ok() {
        let t = TempDir::new("empty");
        assert!(read_folder(&t.0).unwrap().is_empty());
    }

    #[test]
    fn missing_folder_is_an_error() {
        let t = TempDir::new("missing");
        assert!(read_folder(&t.0.join("nope")).is_err());
    }

    #[test]
    fn a_file_is_not_a_folder() {
        let t = TempDir::new("notdir");
        fs::write(t.0.join("f"), b"").unwrap();
        assert!(read_folder(&t.0.join("f")).is_err());
    }

    #[test]
    #[ignore = "slow benchmark: cargo test --release -- --ignored --nocapture"]
    fn bench_100k_files() {
        let t = TempDir::new("bench");
        for i in 0..100_000 {
            fs::write(t.0.join(format!("file{i}.txt")), b"").unwrap();
        }
        let start = std::time::Instant::now();
        let got = read_folder(&t.0).unwrap();
        println!("listed {} entries in {:?}", got.len(), start.elapsed());
        assert_eq!(got.len(), 100_000);
    }
}
