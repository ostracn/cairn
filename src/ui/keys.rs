use crate::model::{keymap, settings};
use crate::ui::app::Explorer;
use gpui_kit::*;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::SystemTime;

/// What the key table was built from, kept so a changed settings file can rebuild it.
struct Installed {
    path: Option<PathBuf>,
    stamp: Option<SystemTime>,
    // Everything bound before cairn's own keys (text boxes, lists): replacing the table must keep these.
    framework: Vec<KeyBinding>,
    merged: Vec<keymap::Binding>,
}

impl Global for Installed {}

fn stamp_of(path: &std::path::Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Builds the key table from the defaults plus the user's overrides; returns what it had to ignore.
pub fn install(
    cx: &mut App,
    shortcuts: &[(String, Option<String>)],
    path: Option<PathBuf>,
) -> Vec<String> {
    let framework = match cx.try_global::<Installed>() {
        Some(installed) => installed.framework.clone(),
        None => cx.key_bindings().borrow().bindings().cloned().collect(),
    };
    let stamp = path.as_deref().and_then(stamp_of);
    let (problems, merged) = apply(cx, &framework, shortcuts);
    cx.set_global(Installed {
        path,
        stamp,
        framework,
        merged,
    });
    problems
}

fn apply(
    cx: &mut App,
    framework: &[KeyBinding],
    shortcuts: &[(String, Option<String>)],
) -> (Vec<String>, Vec<keymap::Binding>) {
    let (merged, mut problems) = keymap::merge(keymap::defaults(), shortcuts);
    let mut bound = Vec::new();
    for binding in &merged {
        let Some(command) = keymap::command(binding.command) else {
            continue;
        };
        // Commands whose action does not exist yet stay known names but bind nothing.
        let Some(name) = command.action else { continue };
        let action = match cx.build_action(name, None) {
            Ok(action) => action,
            Err(error) => {
                problems.push(format!(
                    "settings: command `{}` has no action: {error}",
                    command.name
                ));
                continue;
            }
        };
        let context = keymap::context(command.context, &binding.key);
        let predicate = match KeyBindingContextPredicate::parse(&context) {
            Ok(predicate) => Rc::new(predicate),
            Err(error) => {
                problems.push(format!("settings: context `{context}`: {error}"));
                continue;
            }
        };
        match KeyBinding::load(&binding.key, action, Some(predicate), false, None, cx) {
            Ok(loaded) => bound.push(loaded),
            Err(error) => problems.push(format!(
                "settings: shortcut `{}`: {error}, ignored",
                binding.key
            )),
        }
    }
    cx.clear_key_bindings();
    cx.bind_keys(framework.iter().cloned().chain(bound));
    (problems, merged)
}

/// The shortcut list as the installed key table holds it.
pub fn listing(cx: &App) -> Vec<keymap::ListRow> {
    match cx.try_global::<Installed>() {
        Some(installed) => keymap::listing(&installed.merged),
        None => keymap::listing(&keymap::defaults()),
    }
}

/// The settings file the keys were installed from.
pub fn settings_path(cx: &App) -> Option<PathBuf> {
    match cx.try_global::<Installed>() {
        Some(installed) => installed.path.clone(),
        None => settings::path(),
    }
}

/// Rebuilds the table when the settings file changed since it was last read; None means no change.
pub fn reload(cx: &mut App) -> Option<Vec<String>> {
    let installed = cx.try_global::<Installed>()?;
    let path = installed.path.clone()?;
    let stamp = stamp_of(&path);
    if stamp == installed.stamp {
        return None;
    }
    let framework = installed.framework.clone();
    let (settings, mut problems) = settings::load_from(&path);
    let (applied, merged) = apply(cx, &framework, &settings.shortcuts);
    problems.extend(applied);
    let installed = cx.global_mut::<Installed>();
    installed.stamp = stamp;
    installed.merged = merged;
    Some(problems)
}

/// Reloads the shortcuts each time the window becomes active.
pub fn watch(window: &mut Window, cx: &mut Context<Explorer>) {
    cx.observe_window_activation(window, |explorer, window, cx| {
        if !window.is_window_active() {
            return;
        }
        if let Some(problems) = reload(cx) {
            explorer.set_problems(problems);
            cx.notify();
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::install;
    use crate::model::listing::tests::TempDir;
    use crate::model::{keymap, settings};
    use crate::ui::app::Explorer;
    use gpui_kit::TestAppContext;
    use gpui_kit::{App, AppContext as _, Keystroke, WindowOptions};

    fn bound(cx: &App, key: &'static str) -> usize {
        let stroke = Keystroke::parse(key).unwrap();
        cx.key_bindings()
            .borrow()
            .all_bindings_for_input(&[stroke])
            .len()
    }

    // Commands whose action does not exist yet; each one turns on when its action is added.
    const PENDING: [&str; 0] = [];

    fn check_defaults(cx: &mut App) {
        gpui_kit::init(cx);
        let problems = install(cx, &[], None);
        assert!(problems.is_empty(), "{problems:?}");
        let mut pending: Vec<_> = keymap::COMMANDS
            .iter()
            .filter(|c| c.action.is_none())
            .map(|c| c.name)
            .collect();
        let mut expected: Vec<_> = PENDING.to_vec();
        pending.sort();
        expected.sort();
        assert_eq!(pending, expected);
        // Every named action exists, and every action cairn defines is some command's.
        let mut mine: Vec<_> = cx
            .all_action_names()
            .iter()
            .copied()
            .filter(|n| n.starts_with("cairn::"))
            .collect();
        let mut named: Vec<_> = keymap::COMMANDS.iter().filter_map(|c| c.action).collect();
        for name in &named {
            assert!(
                cx.build_action(name, None).is_ok(),
                "{name} is not an action"
            );
        }
        for c in keymap::COMMANDS.iter().filter(|c| c.action.is_some()) {
            assert!(!c.keys.is_empty(), "{} has no default key", c.name);
        }
        mine.sort();
        named.sort();
        assert_eq!(mine, named);
        for key in keymap::defaults() {
            let text: &'static str = Box::leak(key.key.into_boxed_str());
            assert!(Keystroke::parse(text).is_ok(), "bad default key {text}");
        }
    }

    #[gpui_kit::test]
    fn defaults_are_valid_and_pending_ones_have_no_action(cx: &mut TestAppContext) {
        cx.update(check_defaults);
    }

    fn check_user_keys(cx: &mut App) {
        gpui_kit::init(cx);
        let shortcuts = vec![
            ("ctrl-d".to_string(), Some("delete".to_string())),
            ("f9".to_string(), None),
            ("ctrl-k".to_string(), Some("launch_rockets".to_string())),
        ];
        let problems = install(cx, &shortcuts, None);
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("launch_rockets"));
        assert_eq!(bound(cx, "ctrl-d"), 1);
        assert_eq!(bound(cx, "f9"), 0);
        assert_eq!(bound(cx, "f5"), 1);
        assert_eq!(bound(cx, "ctrl-k"), 0);
        // Text boxes keep their own keys after the table is rebuilt.
        assert!(bound(cx, "backspace") >= 2);
    }

    #[gpui_kit::test]
    fn user_keys_are_bound_and_bad_ones_reported(cx: &mut TestAppContext) {
        cx.update(check_user_keys);
    }

    fn reload_scenario(cx: &mut TestAppContext) {
        let dir = TempDir::new("keys-reload");
        let file = dir.0.join("settings.json");
        std::fs::write(&file, r#"{"shortcuts": {"ctrl-d": "delete"}}"#).unwrap();
        cx.update(|cx| {
            gpui_kit::init(cx);
            let (settings, _) = settings::load_from(&file);
            install(cx, &settings.shortcuts, Some(file.clone()));
            assert_eq!(bound(cx, "ctrl-d"), 1);
        });
        let (explorer, cx) = cx.add_window_view(Explorer::new);
        // An untouched file is not read again.
        assert!(cx.update(|_, cx| super::reload(cx)).is_none());
        std::fs::write(
            &file,
            r#"{"shortcuts": {"ctrl-d": null, "ctrl-e": "rename", "f7": "nope"}}"#,
        )
        .unwrap();
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
        std::fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(later)
            .unwrap();
        // Another window takes the activation; handing it back is what reloads the keys.
        cx.update(|_, cx| {
            cx.open_window(WindowOptions::default(), |_, cx| {
                cx.new(|_| gpui_kit::Empty)
            })
            .detach();
        });
        cx.run_until_parked();
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert_eq!(bound(cx, "ctrl-d"), 0);
            assert_eq!(bound(cx, "ctrl-e"), 1);
        });
        let problems = explorer.read_with(cx, |e, _| e.problems().to_vec());
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].contains("nope"));
    }

    #[gpui_kit::test]
    fn the_table_reloads_after_the_file_changed(cx: &mut TestAppContext) {
        reload_scenario(cx);
    }

    #[gpui_kit::test]
    fn f1_rebuilds_the_key_table_so_the_list_matches_what_keys_do(cx: &mut TestAppContext) {
        use gpui_kit::test::TestWindowExt as _;
        let dir = TempDir::new("keys-f1-reload");
        let file = dir.0.join("settings.json");
        std::fs::write(&file, r#"{"shortcuts": {"ctrl-d": "delete"}}"#).unwrap();
        cx.update(|cx| {
            gpui_kit::init(cx);
            let (settings, _) = settings::load_from(&file);
            install(cx, &settings.shortcuts, Some(file.clone()));
        });
        let (_explorer, cx) = cx.add_window_view(Explorer::new);
        cx.run_until_parked();
        std::fs::write(&file, r#"{"shortcuts": {"ctrl-d": null, "ctrl-e": "rename"}}"#).unwrap();
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
        std::fs::File::options().write(true).open(&file).unwrap().set_modified(later).unwrap();
        cx.update(|window, cx| window.press("f1", cx));
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert_eq!(bound(cx, "ctrl-e"), 1, "F1 lists keys the table does not hold");
            assert_eq!(bound(cx, "ctrl-d"), 0);
        });
    }
}
