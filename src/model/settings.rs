use serde_json::Value;
use std::path::{Path, PathBuf};

/// What cairn reads from `%APPDATA%\cairn\settings.json`.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub transparency: bool,
    /// Key text to command name, in file order; `None` removes that key's default.
    pub shortcuts: Vec<(String, Option<String>)>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            transparency: true,
            shortcuts: Vec::new(),
        }
    }
}

/// What a new settings file holds: the defaults written out, plus one working shortcut.
pub const EXAMPLE: &str =
    "{\n  \"transparency\": true,\n  \"shortcuts\": {\n    \"ctrl-d\": \"delete\"\n  }\n}\n";

/// Creates the file with `EXAMPLE` only when it is missing; an existing file is never touched.
pub fn ensure_file(path: &Path) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
    {
        Ok(mut file) => std::io::Write::write_all(&mut file, EXAMPLE.as_bytes()),
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(error),
    }
}

pub fn path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join("cairn").join("settings.json"))
}

/// Never fails: whatever cannot be read becomes a message and the default stays.
pub fn load() -> (Settings, Vec<String>) {
    match path() {
        Some(path) => load_from(&path),
        None => (
            Settings::default(),
            vec!["settings: APPDATA is not set, using defaults".into()],
        ),
    }
}

pub fn load_from(path: &Path) -> (Settings, Vec<String>) {
    match std::fs::read_to_string(path) {
        Ok(text) => parse(&text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            (Settings::default(), Vec::new())
        }
        Err(error) => (
            Settings::default(),
            vec![format!(
                "settings: could not read {}: {error}",
                path.display()
            )],
        ),
    }
}

pub fn parse(text: &str) -> (Settings, Vec<String>) {
    let mut settings = Settings::default();
    let mut problems = Vec::new();
    let value: Value = match serde_json::from_str(text) {
        Ok(value) => value,
        Err(error) => {
            problems.push(format!(
                "settings: line {}, column {}: {error}",
                error.line(),
                error.column()
            ));
            return (settings, problems);
        }
    };
    let Value::Object(map) = value else {
        problems.push("settings: the file must hold one JSON object".into());
        return (settings, problems);
    };
    for (name, value) in &map {
        match (name.as_str(), value) {
            ("transparency", Value::Bool(on)) => settings.transparency = *on,
            ("transparency", _) => {
                problems.push("settings: `transparency` must be true or false".into())
            }
            ("shortcuts", Value::Object(keys)) => {
                for (key, command) in keys {
                    match command {
                        Value::String(command) => settings
                            .shortcuts
                            .push((key.clone(), Some(command.clone()))),
                        Value::Null => settings.shortcuts.push((key.clone(), None)),
                        _ => problems.push(format!(
                            "settings: shortcut `{key}` must be a command name or null"
                        )),
                    }
                }
            }
            ("shortcuts", _) => {
                problems.push("settings: `shortcuts` must be an object of key to command".into())
            }
            _ => problems.push(format!("settings: unknown setting `{name}`, ignored")),
        }
    }
    (settings, problems)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::listing::tests::TempDir;

    #[test]
    fn a_missing_file_means_defaults_and_no_message() {
        let dir = TempDir::new("settings-missing");
        let (settings, problems) = load_from(&dir.0.join("settings.json"));
        assert_eq!(settings, Settings::default());
        assert!(problems.is_empty());
    }

    #[test]
    fn broken_json_names_line_and_column_and_keeps_defaults() {
        let dir = TempDir::new("settings-broken");
        let file = dir.0.join("settings.json");
        std::fs::write(&file, "{\n  \"transparency\": false,\n  oops\n}").unwrap();
        let (settings, problems) = load_from(&file);
        assert!(settings.transparency);
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("line 3, column"), "{}", problems[0]);
    }

    #[test]
    fn a_good_file_is_read() {
        let (settings, problems) =
            parse(r#"{"transparency": false, "shortcuts": {"ctrl-d": "delete", "f9": null}}"#);
        assert!(problems.is_empty());
        assert!(!settings.transparency);
        assert_eq!(
            settings.shortcuts,
            vec![
                ("ctrl-d".into(), Some("delete".into())),
                ("f9".into(), None)
            ]
        );
    }

    #[test]
    fn wrong_types_are_reported_and_the_rest_still_applies() {
        let (settings, problems) =
            parse(r#"{"transparency": "no", "shortcuts": {"a": 1, "b": "copy"}}"#);
        assert!(settings.transparency);
        assert_eq!(settings.shortcuts, vec![("b".into(), Some("copy".into()))]);
        assert_eq!(problems.len(), 2);
        assert!(problems.iter().any(|p| p.contains("transparency")));
        assert!(problems.iter().any(|p| p.contains("shortcut `a`")));
        let (_, problems) = parse(r#"{"shortcuts": []}"#);
        assert_eq!(problems.len(), 1);
        let (_, problems) = parse("[1]");
        assert_eq!(problems.len(), 1);
    }

    #[test]
    fn unknown_fields_are_reported() {
        let (settings, problems) = parse(r#"{"colour": "red", "transparency": false}"#);
        assert!(!settings.transparency);
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("colour"));
    }

    #[test]
    fn ensure_file_writes_a_working_example_once_and_never_overwrites() {
        let dir = TempDir::new("settings-ensure");
        let file = dir.0.join("cairn").join("settings.json");
        ensure_file(&file).unwrap();
        let (settings, problems) = load_from(&file);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(
            settings.shortcuts,
            [("ctrl-d".to_string(), Some("delete".to_string()))]
        );
        let (_, rejected) =
            crate::model::keymap::merge(crate::model::keymap::defaults(), &settings.shortcuts);
        assert!(rejected.is_empty());
        std::fs::write(&file, "{\"transparency\": false}").unwrap();
        ensure_file(&file).unwrap();
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "{\"transparency\": false}"
        );
    }
}
