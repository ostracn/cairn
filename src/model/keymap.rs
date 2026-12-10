/// One named command: the action that runs it (None until the action exists), the key context it
/// is bound in, and its default keys in GPUI's text form.
pub struct Command {
    pub name: &'static str,
    pub action: Option<&'static str>,
    pub context: &'static str,
    pub keys: &'static [&'static str],
}

const fn cmd(
    name: &'static str,
    action: Option<&'static str>,
    context: &'static str,
    keys: &'static [&'static str],
) -> Command {
    Command {
        name,
        action,
        context,
        keys,
    }
}

pub const COMMANDS: &[Command] = &[
    cmd("open", Some("cairn::OpenSelected"), "Tab", &["enter"]),
    cmd(
        "open_in_new_tab",
        Some("cairn::OpenInNewTab"),
        "Tab",
        &["ctrl-enter"],
    ),
    cmd(
        "copy",
        Some("cairn::CopySelected"),
        "Tab",
        &["ctrl-c", "ctrl-insert"],
    ),
    cmd("cut", Some("cairn::CutSelected"), "Tab", &["ctrl-x"]),
    cmd(
        "paste",
        Some("cairn::Paste"),
        "Tab",
        &["ctrl-v", "shift-insert"],
    ),
    cmd("undo", Some("cairn::Undo"), "Tab", &["ctrl-z"]),
    cmd("rename", Some("cairn::RenameSelected"), "Tab", &["f2"]),
    cmd(
        "delete",
        Some("cairn::DeleteSelected"),
        "Tab",
        &["delete", "ctrl--"],
    ),
    cmd(
        "delete_permanently",
        Some("cairn::DeletePermanently"),
        "Tab",
        &["shift-delete"],
    ),
    cmd(
        "new_folder",
        Some("cairn::NewFolder"),
        "Tab",
        &["ctrl-shift-n", "ctrl-shift-="],
    ),
    cmd("select_all", Some("cairn::SelectAll"), "Tab", &["ctrl-a"]),
    cmd(
        "select_one",
        Some("cairn::SelectOne"),
        "Tab",
        &["shift-space"],
    ),
    cmd(
        "toggle_selection",
        Some("cairn::ToggleSelection"),
        "Tab",
        &["ctrl-space"],
    ),
    cmd(
        "add_to_selection_mode",
        Some("cairn::AddMode"),
        "Tab",
        &["shift-f8"],
    ),
    cmd("extend_mode", Some("cairn::ExtendMode"), "Tab", &["f8"]),
    cmd(
        "toggle_in_mode",
        Some("cairn::ToggleInMode"),
        "Tab && AddMode",
        &["space"],
    ),
    cmd("move_up", Some("cairn::MoveUp"), "Tab", &["up"]),
    cmd("move_down", Some("cairn::MoveDown"), "Tab", &["down"]),
    cmd("move_home", Some("cairn::MoveHome"), "Tab", &["home"]),
    cmd("move_end", Some("cairn::MoveEnd"), "Tab", &["end"]),
    cmd("page_up", Some("cairn::MovePageUp"), "Tab", &["pageup"]),
    cmd(
        "page_down",
        Some("cairn::MovePageDown"),
        "Tab",
        &["pagedown"],
    ),
    cmd(
        "move_first",
        Some("cairn::MoveFirst"),
        "Tab",
        &["ctrl-up", "ctrl-home"],
    ),
    cmd(
        "move_last",
        Some("cairn::MoveLast"),
        "Tab",
        &["ctrl-down", "ctrl-end"],
    ),
    cmd("extend_up", Some("cairn::ExtendUp"), "Tab", &["shift-up"]),
    cmd(
        "extend_down",
        Some("cairn::ExtendDown"),
        "Tab",
        &["shift-down"],
    ),
    cmd(
        "extend_home",
        Some("cairn::ExtendHome"),
        "Tab",
        &["shift-home"],
    ),
    cmd(
        "extend_end",
        Some("cairn::ExtendEnd"),
        "Tab",
        &["shift-end"],
    ),
    cmd(
        "extend_page_up",
        Some("cairn::ExtendPageUp"),
        "Tab",
        &["shift-pageup"],
    ),
    cmd(
        "extend_page_down",
        Some("cairn::ExtendPageDown"),
        "Tab",
        &["shift-pagedown"],
    ),
    cmd(
        "extend_first",
        Some("cairn::ExtendFirst"),
        "Tab",
        &["ctrl-shift-up", "ctrl-shift-home"],
    ),
    cmd(
        "extend_last",
        Some("cairn::ExtendLast"),
        "Tab",
        &["ctrl-shift-down", "ctrl-shift-end"],
    ),
    cmd(
        "next_tab",
        Some("cairn::NextTab"),
        "Explorer",
        &["ctrl-pagedown", "ctrl-tab"],
    ),
    cmd(
        "previous_tab",
        Some("cairn::PreviousTab"),
        "Explorer",
        &["ctrl-pageup", "ctrl-shift-tab"],
    ),
    cmd(
        "new_tab",
        Some("cairn::NewTab"),
        "Explorer",
        &["ctrl-t", "shift-f11"],
    ),
    cmd(
        "close_tab",
        Some("cairn::CloseTab"),
        "Explorer",
        &["ctrl-w", "ctrl-f4"],
    ),
    cmd(
        "go_to",
        Some("cairn::GoTo"),
        "Tab",
        &["ctrl-g", "ctrl-l", "alt-d"],
    ),
    cmd("find", Some("cairn::Find"), "Tab", &["ctrl-f"]),
    cmd("refresh", Some("cairn::Refresh"), "Explorer", &["f5", "f9"]),
    cmd(
        "properties",
        Some("cairn::Properties"),
        "Tab",
        &["alt-enter", "ctrl-1"],
    ),
    cmd(
        "context_menu",
        Some("cairn::ContextMenu"),
        "Tab",
        &["shift-f10", "menu"],
    ),
    cmd("back", Some("cairn::GoBack"), "Tab", &["alt-left"]),
    cmd("forward", Some("cairn::GoForward"), "Tab", &["alt-right"]),
    cmd("up", Some("cairn::GoUp"), "Tab", &["alt-up", "backspace"]),
    cmd("cancel", Some("cairn::CancelPrompt"), "Tab", &["escape"]),
    cmd(
        "show_shortcuts",
        Some("cairn::ShowShortcuts"),
        "Explorer",
        &["f1"],
    ),
];

/// One line of the F1 list: a command and every key bound to it, each marked when it is the user's own.
#[derive(Debug, Clone, PartialEq)]
pub struct ListRow {
    pub name: &'static str,
    pub keys: Vec<(String, bool)>,
}

/// Every command in table order with its keys from the merged bindings; a command whose keys were
/// all removed is still listed, with none.
pub fn listing(bindings: &[Binding]) -> Vec<ListRow> {
    COMMANDS
        .iter()
        .map(|c| ListRow {
            name: c.name,
            keys: bindings
                .iter()
                .filter(|b| b.command == c.name)
                .map(|b| (display_key(&b.key), b.user))
                .collect(),
        })
        .collect()
}

/// `ctrl-shift-n` as `Ctrl+Shift+N`; several strokes stay separated by a space.
pub fn display_key(key: &str) -> String {
    key.split_whitespace()
        .map(|stroke| {
            let mut rest = stroke;
            let mut parts: Vec<String> = Vec::new();
            while let Some((word, tail)) = rest.split_once('-') {
                if modifier(word).is_none() || tail.is_empty() {
                    break;
                }
                parts.push(capital(word));
                rest = tail;
            }
            parts.push(capital(rest));
            parts.join("+")
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn capital(word: &str) -> String {
    let mut chars = word.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

pub fn command(name: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|c| c.name == name)
}

/// One key bound to one command; `user` marks keys that came from the settings file.
#[derive(Debug, Clone, PartialEq)]
pub struct Binding {
    pub key: String,
    pub command: &'static str,
    pub user: bool,
}

pub fn defaults() -> Vec<Binding> {
    COMMANDS
        .iter()
        .flat_map(|c| {
            c.keys.iter().map(|key| Binding {
                key: (*key).to_string(),
                command: c.name,
                user: false,
            })
        })
        .collect()
}

const MODIFIERS: [&str; 5] = ["ctrl", "alt", "shift", "cmd", "fn"];

fn modifier(word: &str) -> Option<&'static str> {
    Some(match word {
        "ctrl" | "control" => "ctrl",
        "alt" | "option" => "alt",
        "shift" => "shift",
        "cmd" | "win" | "super" | "meta" => "cmd",
        "fn" => "fn",
        _ => return None,
    })
}

/// Lower-cases a key and puts its modifiers in a fixed order, so `Shift-Ctrl-D` and
/// `ctrl-shift-d` are one key. Several strokes are separated by spaces.
pub fn canonical_key(key: &str) -> Result<String, String> {
    let mut strokes = Vec::new();
    for stroke in key.split_whitespace() {
        let mut rest = stroke.to_lowercase();
        let mut held: Vec<&str> = Vec::new();
        while let Some((word, tail)) = rest.split_once('-') {
            match modifier(word) {
                Some(m) if !tail.is_empty() => {
                    held.push(m);
                    rest = tail.to_string();
                }
                _ => break,
            }
        }
        if modifier(&rest).is_some() || (rest.len() > 1 && rest.contains('-')) {
            return Err(format!("`{key}` is not a valid key"));
        }
        let mut out: Vec<&str> = MODIFIERS
            .iter()
            .copied()
            .filter(|m| held.contains(m))
            .collect();
        out.push(&rest);
        strokes.push(out.join("-"));
    }
    if strokes.is_empty() {
        return Err("an empty key".into());
    }
    Ok(strokes.join(" "))
}

/// A key that types text (a bare letter, digit or space, with or without Shift) must leave a
/// focused text box alone, so its binding only applies outside inputs.
pub fn context(base: &str, key: &str) -> String {
    // A chord is decided by its first stroke, the one that reaches a focused text box.
    let typing = canonical_key(key).is_ok_and(|k| {
        let k = k.split(' ').next().unwrap_or("").to_string();
        let last = if k.ends_with('-') {
            "-"
        } else {
            k.rsplit('-').next().unwrap_or("")
        };
        let held = k[..k.len() - last.len()].trim_end_matches('-');
        held
                .split('-')
                .filter(|m| !m.is_empty())
                .all(|m| m == "shift")
            && (last == "space" || last.chars().count() == 1)
    });
    if typing {
        format!("{base} && !Input")
    } else {
        base.to_string()
    }
}

/// Applies the user's overrides over the defaults. A key bound to a command replaces whatever that
/// key did; `None` removes it. Problems are returned as messages and the rest still applies.
pub fn merge(
    defaults: Vec<Binding>,
    overrides: &[(String, Option<String>)],
) -> (Vec<Binding>, Vec<String>) {
    let mut bindings = defaults;
    let mut problems = Vec::new();
    for (key, name) in overrides {
        let key = match canonical_key(key) {
            Ok(key) => key,
            Err(error) => {
                problems.push(format!("settings: shortcut {error}, ignored"));
                continue;
            }
        };
        match name {
            None => bindings.retain(|b| b.key != key),
            Some(name) => match command(name) {
                None => problems.push(format!(
                    "settings: shortcut `{key}`: unknown command `{name}`, ignored"
                )),
                Some(found) => {
                    bindings.retain(|b| b.key != key);
                    bindings.push(Binding {
                        key,
                        command: found.name,
                        user: true,
                    });
                }
            },
        }
    }
    (bindings, problems)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn over(list: &[(&str, Option<&str>)]) -> Vec<(String, Option<String>)> {
        list.iter()
            .map(|(k, c)| (k.to_string(), c.map(String::from)))
            .collect()
    }

    fn commands_of(bindings: &[Binding], key: &str) -> Vec<&'static str> {
        bindings
            .iter()
            .filter(|b| b.key == key)
            .map(|b| b.command)
            .collect()
    }

    #[test]
    fn names_and_default_keys_are_unique() {
        let mut names: Vec<_> = COMMANDS.iter().map(|c| c.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), COMMANDS.len());
        let mut keys: Vec<_> = defaults().into_iter().map(|b| b.key).collect();
        let count = keys.len();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), count, "a default key is bound twice");
        for key in keys {
            assert_eq!(
                canonical_key(&key).unwrap(),
                key,
                "default key not canonical"
            );
        }
    }

    #[test]
    fn a_new_key_is_added_and_the_default_stays() {
        let (merged, problems) = merge(defaults(), &over(&[("ctrl-d", Some("delete"))]));
        assert!(problems.is_empty());
        assert_eq!(commands_of(&merged, "ctrl-d"), ["delete"]);
        assert_eq!(commands_of(&merged, "delete"), ["delete"]);
        assert!(merged.iter().find(|b| b.key == "ctrl-d").unwrap().user);
        assert!(!merged.iter().find(|b| b.key == "delete").unwrap().user);
    }

    #[test]
    fn a_default_key_can_be_rebound_and_modifier_order_does_not_matter() {
        let (merged, problems) = merge(defaults(), &over(&[("Shift-Ctrl-N", Some("rename"))]));
        assert!(problems.is_empty());
        assert_eq!(commands_of(&merged, "ctrl-shift-n"), ["rename"]);
    }

    #[test]
    fn null_removes_a_default() {
        let (merged, problems) = merge(defaults(), &over(&[("f9", None), ("ctrl-q", None)]));
        assert!(problems.is_empty());
        assert!(commands_of(&merged, "f9").is_empty());
        assert_eq!(commands_of(&merged, "f5"), ["refresh"]);
    }

    #[test]
    fn an_unknown_command_is_reported_and_ignored() {
        let before = defaults();
        let (merged, problems) =
            merge(before.clone(), &over(&[("ctrl-k", Some("launch_rockets"))]));
        assert_eq!(merged, before);
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("launch_rockets"));
    }

    #[test]
    fn a_bad_key_is_reported_and_the_rest_still_applies() {
        let (merged, problems) = merge(
            defaults(),
            &over(&[
                ("ctrl-", Some("copy")),
                ("ctrl-shift", Some("copy")),
                ("", None),
                ("f7", Some("copy")),
            ]),
        );
        assert_eq!(problems.len(), 3, "{problems:?}");
        assert_eq!(commands_of(&merged, "f7"), ["copy"]);
    }

    #[test]
    fn keys_with_a_dash_as_the_key_are_understood() {
        assert_eq!(canonical_key("ctrl--").unwrap(), "ctrl--");
        assert_eq!(canonical_key("Alt-Ctrl-Left").unwrap(), "ctrl-alt-left");
        assert_eq!(canonical_key("ctrl-k ctrl-c").unwrap(), "ctrl-k ctrl-c");
    }

    #[test]
    fn typing_keys_keep_out_of_text_boxes() {
        assert_eq!(context("Tab", "space"), "Tab && !Input");
        assert_eq!(context("Tab", "shift-space"), "Tab && !Input");
        assert_eq!(context("Tab", "d"), "Tab && !Input");
        assert_eq!(context("Tab", "ctrl-space"), "Tab");
        assert_eq!(context("Tab", "f8"), "Tab");
        assert_eq!(context("Tab", "backspace"), "Tab");
        assert_eq!(context("Explorer", "ctrl--"), "Explorer");
        assert_eq!(context("Tab", "-"), "Tab && !Input");
    }

    #[test]
    fn the_list_shows_every_command_and_marks_the_users_keys() {
        let (merged, _) = merge(
            defaults(),
            &over(&[("ctrl-d", Some("delete")), ("f9", None)]),
        );
        let rows = listing(&merged);
        assert_eq!(rows.len(), COMMANDS.len());
        let delete = rows.iter().find(|r| r.name == "delete").unwrap();
        assert_eq!(
            delete.keys,
            [
                ("Delete".to_string(), false),
                ("Ctrl+-".to_string(), false),
                ("Ctrl+D".to_string(), true)
            ]
        );
        let refresh = rows.iter().find(|r| r.name == "refresh").unwrap();
        assert_eq!(refresh.keys, [("F5".to_string(), false)]);
        let toggle = rows.iter().find(|r| r.name == "toggle_in_mode").unwrap();
        assert_eq!(toggle.keys, [("Space".to_string(), false)]);
        let help = rows.iter().find(|r| r.name == "show_shortcuts").unwrap();
        assert_eq!(help.keys, [("F1".to_string(), false)]);
    }

    #[test]
    fn keys_read_well() {
        assert_eq!(display_key("ctrl-shift-="), "Ctrl+Shift+=");
        assert_eq!(display_key("ctrl--"), "Ctrl+-");
        assert_eq!(display_key("pagedown"), "Pagedown");
        assert_eq!(display_key("ctrl-k ctrl-c"), "Ctrl+K Ctrl+C");
    }

    #[test]
    fn a_chord_that_starts_with_a_typing_key_keeps_out_of_text_boxes() {
        for key in ["g g", "space d", "shift-a ctrl-c", "d f5", "- -"] {
            assert_eq!(context("Tab", key), "Tab && !Input", "{key}");
        }
        assert_eq!(context("Tab", "ctrl-k d"), "Tab");
        assert_eq!(context("Tab", "f8 g"), "Tab");
        assert_eq!(context("Tab", "Shift-G d"), "Tab && !Input");
    }
}
