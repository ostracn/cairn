# Spec Delta

## Purpose
Keyboard shortcuts in cairn: every command has a name, Excel-style default keys are bound, the user can change bindings in a settings file, and keyboard selection modes let people select one or several items without the mouse.

## ADDED Requirements

### Requirement: Named commands with default shortcuts
Every keyboard-reachable command SHALL have a stable name, and cairn SHALL bind default shortcuts modelled on Excel where Excel has an equivalent and on Windows Explorer otherwise:

| Command | Defaults |
|---|---|
| open | Enter |
| open_in_new_tab | Ctrl+Enter |
| copy | Ctrl+C, Ctrl+Insert |
| cut | Ctrl+X |
| paste | Ctrl+V, Shift+Insert |
| undo | Ctrl+Z |
| rename | F2 |
| delete | Delete, Ctrl+- |
| delete_permanently | Shift+Delete |
| new_folder | Ctrl+Shift+N, Ctrl+Shift+= |
| select_all | Ctrl+A |
| select_one | Shift+Space |
| toggle_selection | Ctrl+Space |
| add_to_selection_mode | Shift+F8 |
| extend_mode | F8 |
| toggle_in_mode | Space, only while add-to-selection mode is on and no text box has focus |
| move_up / move_down / move_home / move_end / page_up / page_down | Up, Down, Home, End, PageUp, PageDown |
| move_first / move_last | Ctrl+Up or Ctrl+Home / Ctrl+Down or Ctrl+End |
| extend_up / extend_down / extend_home / extend_end / extend_page_up / extend_page_down / extend_first / extend_last | the same keys with Shift |
| next_tab / previous_tab | Ctrl+PageDown, Ctrl+Tab / Ctrl+PageUp, Ctrl+Shift+Tab |
| new_tab / close_tab | Ctrl+T, Shift+F11 / Ctrl+W, Ctrl+F4 |
| go_to | Ctrl+G, Ctrl+L, Alt+D |
| find | Ctrl+F |
| refresh | F5, F9 |
| properties | Alt+Enter, Ctrl+1 |
| context_menu | Shift+F10, Menu key |
| back / forward / up | Alt+Left / Alt+Right / Alt+Up, Backspace |
| cancel | Escape |
| show_shortcuts | F1 |

#### Scenario: Excel-style row selection
- **WHEN** three items are selected and the user moves the cursor to a fourth and presses Shift+Space
- **THEN** only the fourth item is selected

#### Scenario: Jump to the last item
- **WHEN** the cursor is on the first of 500 items and the user presses Ctrl+Down
- **THEN** the cursor is on the last item and the list scrolls to show it

#### Scenario: Extend to the first item
- **WHEN** the cursor is on item 40 and the user presses Ctrl+Shift+Up
- **THEN** items 1 to 40 are selected

### Requirement: Select several items with the keyboard
The user SHALL be able to build a selection of non-adjacent items using only the keyboard.

#### Scenario: Toggle the current item
- **WHEN** the user presses Ctrl+Space on an unselected item
- **THEN** that item is added to the selection and the others stay selected
- **WHEN** the user presses Ctrl+Space again on the same item
- **THEN** it is removed from the selection

#### Scenario: Add-to-selection mode
- **WHEN** the user presses Shift+F8, then moves with the arrow keys
- **THEN** the cursor moves without changing the selection
- **WHEN** the user presses Space
- **THEN** the item under the cursor is added to or removed from the selection
- **WHEN** the user presses Shift+F8 or Escape
- **THEN** the mode ends and the selection stays

#### Scenario: Extend mode
- **WHEN** the user presses F8, then presses Down three times
- **THEN** the selection grows to the four items from the anchor, as if Shift were held, until F8 or Escape ends the mode

### Requirement: User-defined shortcuts
cairn SHALL read shortcut overrides from `%APPDATA%\cairn\settings.json`. An override binds a key to a command, rebinds a default key to another command, or removes a default by binding it to `null`. Keys the user does not mention keep their defaults.

#### Scenario: Rebind a key
- **WHEN** the settings file binds `ctrl-d` to `delete`
- **THEN** pressing Ctrl+D deletes the selection, and Delete still does too

#### Scenario: Remove a default
- **WHEN** the settings file binds `f9` to `null`
- **THEN** pressing F9 does nothing

#### Scenario: Changes apply without restarting
- **WHEN** the user saves the settings file and switches back to cairn
- **THEN** the new bindings are active

### Requirement: Bad settings never break cairn
A settings file that is missing, unreadable, not valid JSON, names an unknown command, or has a key that cannot be parsed SHALL NOT stop cairn from starting. cairn SHALL keep every binding it could read plus the defaults, and show the user which lines it ignored and why.

#### Scenario: Unknown command
- **WHEN** the settings file binds `ctrl-k` to `launch_rockets`
- **THEN** cairn starts, Ctrl+K does nothing, and a message names `launch_rockets` as an unknown command

#### Scenario: Broken JSON
- **WHEN** the settings file is not valid JSON
- **THEN** cairn starts with default shortcuts and transparency on, and a message gives the line and column of the error

### Requirement: Shortcut list
F1, or the show_shortcuts command, SHALL show every command with its current keys, marking keys changed by the user, and offer a button that opens the settings file in the default editor, creating it with a small working example if it does not exist.

#### Scenario: Viewing shortcuts after a change
- **WHEN** the user has bound `ctrl-d` to `delete` and presses F1
- **THEN** the list shows delete with Delete, Ctrl+- and Ctrl+D, with Ctrl+D marked as the user's own
