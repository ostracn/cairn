# Integration checks

Automated part: `cargo clippy --all-targets -- -D warnings` and `cargo test` (see the end of the branch log for the run). Tests are cited as file:line of the test function.

| Scenario | How verified | Status |
|---|---|---|
| **keyboard-shortcuts** | | |
| Excel-style row selection | `shift_space_selects_one_and_ctrl_space_toggles` (src/ui/tab.rs:1900), `select_one_and_toggle_follow_the_cursor` (src/ui/rows.rs:773) | auto |
| Jump to the last item | `ctrl_arrows_jump_to_the_ends_of_a_long_folder` (src/ui/tab.rs:1871), `jumps_and_extends_reach_the_ends_of_a_long_folder` (src/ui/rows.rs:752) | auto |
| Extend to the first item | `jumps_and_extends_reach_the_ends_of_a_long_folder` (src/ui/rows.rs:752) | auto |
| Toggle the current item | `shift_space_selects_one_and_ctrl_space_toggles` (src/ui/tab.rs:1900) | auto |
| Add-to-selection mode | `add_mode_and_extend_mode_follow_the_spec` (src/ui/tab.rs:1920), `add_mode_moves_without_selecting_and_space_toggles` (src/ui/rows.rs:800) | auto |
| Extend mode | `add_mode_and_extend_mode_follow_the_spec` (src/ui/tab.rs:1920), `extend_mode_grows_from_the_anchor_until_it_ends` (src/ui/rows.rs:826) | auto |
| Rebind a key | `a_new_key_is_added_and_the_default_stays` (src/model/keymap.rs:434), `user_keys_are_bound_and_bad_ones_reported` (src/ui/keys.rs:198) | auto |
| Remove a default | `null_removes_a_default` (src/model/keymap.rs:451) | auto |
| Changes apply without restarting | `the_table_reloads_after_the_file_changed` (src/ui/keys.rs:247) (file change and activation; the real window switch: hand check 1) | auto + hand |
| Unknown command | `an_unknown_command_is_reported_and_ignored` (src/model/keymap.rs:459) | auto |
| Broken JSON | `broken_json_names_line_and_column_and_keeps_defaults` (src/model/settings.rs:132), `a_broken_settings_file_shows_a_dismissible_bar` (src/ui/app.rs:643) | auto |
| Viewing shortcuts after a change | `f1_list_shows_commands_with_the_users_keys_marked` (src/ui/app.rs:736), `the_list_shows_every_command_and_marks_the_users_keys` (src/model/keymap.rs:503); Escape closes the list: `escape_closes_the_f1_list_before_anything_else` (src/ui/app.rs:722) | auto |
| **window-appearance** | | |
| Windows transparency off, cairn on | `backdrop_choice` (src/shell/appearance.rs:175), `the_backdrop_shows_through_and_the_list_has_a_layer` (src/ui/theme.rs:100) (choice only; content showing through: hand check 2) | auto + hand |
| Windows transparency on | `backdrop_choice` (src/shell/appearance.rs:175) (choice only; acrylic look: hand check 3) | auto + hand |
| cairn transparency off | `backdrop_choice` (src/shell/appearance.rs:175) (choice only; solid window: hand check 4) | auto + hand |
| Bright window behind cairn | `focus_ring_is_visible_on_every_backdrop_and_accent` (src/ui/tokens.rs:203), `icons_and_secondary_text_stay_readable` (src/ui/tokens.rs:219) (computed contrast; seen on screen: hand check 5) | auto + hand |
| Tabbing through controls | focus ring contrast: `focus_ring_is_visible_on_every_backdrop_and_accent` (src/ui/tokens.rs:203); the ring on screen: hand check 6 | auto + hand |
| Screen reader on the toolbar | `toolbar_buttons_have_accessible_names` (src/ui/tab.rs:1213) (names set; UI Automation listing: hand check 7) | auto + hand |
| Selecting files (status bar) | `selection_shows_count_and_size` (src/ui/status.rs:37), `counts_and_plurals` (src/ui/status.rs:30) | auto |
| Status bar add-to-selection mode | `mode_label_goes_last` (src/ui/status.rs:46), `status_line_shows_the_selection_mode_and_follows_it` (src/ui/tab.rs:2011) | auto |
| Empty folder | `an_empty_folder_says_so_and_a_filled_one_does_not` (src/ui/tab.rs:1177), `empty_messages_say_why_the_list_is_blank` (src/ui/rows.rs:940) | auto |

## Hand checks (pending owner)

Run `cargo run --release` first.

1. Bind `ctrl-d` to `delete` in the settings file, save, switch from the editor back to cairn: Ctrl+D deletes the selection.
2. Windows Transparency effects off, `transparency` true: a window behind cairn shows through the sidebar, title bar and toolbar.
3. Windows Transparency effects on: the blurred acrylic backdrop shows.
4. Set `"transparency": false`: the window is solid and nothing behind it shows.
5. Put a white window behind cairn in dark mode: names, headers and sidebar labels stay clearly readable.
6. Press Tab through the address bar, filter box and file list: each shows a 2px accent ring.
7. List cairn's controls with a UI Automation inspector: back, forward, up, refresh, new tab, close tab and the address bar have non-empty names.
