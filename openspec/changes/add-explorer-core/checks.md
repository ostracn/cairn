# Integration checks

Automated part run on 2026-12-10: `cargo clippy --all-targets -- -D warnings` clean, `cargo test` 80 passed and 2 ignored (the 100,000-file benchmark and the real-clipboard round trip), `cargo build --release` ok, `target/release/cairn.exe` ran 8 s with no panic and no early exit, then was stopped.

Ignored tests: `cargo test -- --ignored` (this overwrites the desktop clipboard).

| Scenario | How verified | Status |
|---|---|---|
| **file-browsing** | | |
| Open a folder | `lists_files_folders_and_hidden` (src/model/listing.rs:63); `size_text_units` (src/ui/rows.rs:424), `type_text_cases` (src/ui/rows.rs:433) | auto (columns drawn: hand check 1) |
| Folder cannot be read | `typed_missing_path_shows_error_and_keeps_folder` (src/ui/tab.rs:803), `missing_folder_is_an_error` (src/model/listing.rs:97) (missing path; a real access-denied folder: hand check 2) | auto + hand |
| Folder with 100,000 files | `bench_100k_files` (src/model/listing.rs:111) (ignored, run with --ignored), `system32_lists_without_blocking` (src/ui/tab.rs:950); smooth scrolling: hand check 3 | auto + hand |
| Sort by size | `header_click_sorts_then_reverses` (src/ui/rows.rs:325), `folders_first_in_both_directions` (src/model/sort.rs:113) | auto |
| Number-aware names | `natural_names` (src/model/sort.rs:91) | auto |
| Back and forward | `back_and_forward` (src/model/history.rs:75), `back_forward_up_and_refresh` (src/ui/tab.rs:828) | auto |
| Typed path | `typed_path_opens_that_folder` (src/ui/tab.rs:777) | auto |
| Typed path does not exist | `typed_missing_path_shows_error_and_keeps_folder` (src/ui/tab.rs:803) | auto |
| Toggle hidden items | `hidden_toggle_shows_hidden_file` (src/ui/tab.rs:960) | auto |
| Independent tabs | `tabs_keep_their_own_folder_and_history` (src/ui/app.rs:240) | auto |
| Refresh after outside change | `back_forward_up_and_refresh` (src/ui/tab.rs:828) (calls refresh; the F5 key itself: hand check 4) | auto + hand |
| Arrow keys | `arrow_keys_move_selection_and_backspace_goes_up` (src/ui/tab.rs:887) (Down twice from the first row lands on the third) | auto |
| Dark mode | `mode_follows_the_apps_light_theme_value` (src/shell/appearance.rs:48) (mode and accent reading only; the look: hand check 5) | auto + hand |
| **file-operations** | | |
| Open a document | by hand (hand check 6) | pending owner |
| Open a folder | `double_click_and_enter_open_a_folder_in_the_tab` (src/ui/tab.rs:927) | auto |
| Multi-select delete | `clicks_select_rows_and_ctrl_a_selects_all` (src/ui/tab.rs:862), `shift_delete_asks_first_then_deletes_selected_items` (src/ui/tab.rs:1053) (permanent path); Recycle Bin: hand check 7 | auto + hand |
| Name clash | `new_folder_numbers_selects_and_starts_rename` (src/ui/tab.rs:985) | auto |
| Valid rename | `rename_validates_applies_and_undoes` (src/ui/tab.rs:1014) | auto |
| Invalid name | `rename_validates_applies_and_undoes` (src/ui/tab.rs:1014), `rejects_reserved_with_or_without_extension` (src/model/names.rs:89) | auto |
| Copy within cairn | `paste_copies_or_moves_and_undo_reverses` (src/ui/tab.rs:1077) (paste step); Ctrl+C / Ctrl+V keys: hand check 8 | auto + hand |
| Paste from Windows Explorer | by hand (hand check 9) | pending owner |
| Cut and paste moves | `paste_copies_or_moves_and_undo_reverses` (src/ui/tab.rs:1077) (Move), `clipboard_round_trip` (src/shell/clipboard.rs:161) (ignored: touches real clipboard) | auto |
| Paste onto an existing name | `paste_onto_existing_name_never_overwrites` (src/ui/tab.rs:1107), `copy_onto_an_existing_name_does_not_overwrite` (src/shell/fileop.rs:223) (no overwrite); the Windows replace/skip dialog: hand check 10 | auto + hand |
| Large copy | by hand (hand check 11) | pending owner |
| Delete to Recycle Bin | by hand (hand check 7) | pending owner |
| Permanent delete needs confirmation | `shift_delete_asks_first_then_deletes_selected_items` (src/ui/tab.rs:1053) | auto |
| Undo a rename | `rename_validates_applies_and_undoes` (src/ui/tab.rs:1014) | auto |
| File in use | `failed_delete_is_reported_and_file_stays_listed` (src/ui/tab.rs:1243), `deleting_a_file_in_use_reports_and_keeps_it` (src/shell/fileop.rs:266) | auto |
| **file-search** | | |
| Instant filter | `filter_box_narrows_the_folder_as_you_type` (src/ui/tab.rs:1149) | auto |
| Find a nested file | `search_streams_nested_results_and_opens_one` (src/ui/tab.rs:1179), `finds_nested_matches_ignoring_case` (src/model/search.rs:81) | auto |
| Open a result | `search_streams_nested_results_and_opens_one` (src/ui/tab.rs:1179) (folder result; a file result uses the same open path as hand check 6) | auto |
| Cancel a long search | `escape_stops_a_search_then_closes_the_results` (src/ui/tab.rs:1215), `cancel_stops_before_any_result_but_still_reports_done` (src/model/search.rs:130); real C:\ search: hand check 12 | auto + hand |
| Access denied folder | `unreadable_folder_is_counted_and_the_rest_is_searched` (src/model/search.rs:115) | auto |
| Junction loop | `junction_loop_lists_each_real_file_once` (src/model/search.rs:101) | auto |
| **shell-integration** | | |
| App menu entry appears | `menu_for_a_file_has_items` (src/shell/menu.rs:173) (menu builds only); entry and running it: hand check 13 | auto + hand |
| Background menu | `menu_for_the_folder_background_has_items` (src/shell/menu.rs:182) (builds only): hand check 14 | auto + hand |
| Show properties | by hand (hand check 15) | pending owner |
| Extract via context menu | by hand (hand check 16) | pending owner |

## Hand checks (pending owner)

Run `cargo run --release` first.

1. Open C:\Windows\System32: each row shows a name, a type, a size (files only) and a modified time, and the list scrolls.
2. Right-click a folder you cannot read (for example a locked folder under C:\Users from another account), open it in cairn: an error names the folder and the old folder stays shown.
3. Open a folder with 100,000 files (create one with a script): the window keeps responding while it loads and scrolling is smooth.
4. In cairn open a folder, create a file there from another program, press F5: the file appears.
5. Set Windows Settings > Personalization > Colors > Choose your mode to Dark, start cairn: dark colours with the Windows accent on the selected row. Repeat with Light.
6. Double-click a .txt file: it opens in your default text app. Select a file and press Enter: same.
7. Ctrl+click three files, press Delete: all three are in the Recycle Bin and can be restored from there.
8. Select a file, press Ctrl+C, open another folder, press Ctrl+V: a copy appears and the original stays.
9. Copy a file in Windows Explorer, open a folder in cairn, press Ctrl+V: the file is copied in. Then Ctrl+C in cairn and Ctrl+V in Explorer: it is copied there.
10. Paste a file into a folder that already has the same name: Windows asks replace, skip or keep both, and nothing is overwritten until you choose.
11. Paste a 5 GB folder: a progress window with a cancel button appears, the cairn window keeps repainting and responding, and Cancel stops the copy.
12. Type "a" in the filter box and start a search under C:\, then press Escape: the search stops and the results found so far stay.
13. With 7-Zip (or any app that adds a right-click entry) installed, right-click a file: its entry is in the menu; choose it and it runs on the file.
14. Right-click empty space in a folder: the Windows folder menu (New, Paste, Properties) appears.
15. Select a file, press Alt+Enter: the Windows Properties dialog opens. Repeat with a folder.
16. Right-click an archive, extract it into the open folder using the menu: the extracted folder appears when the command finishes (or after F5).
