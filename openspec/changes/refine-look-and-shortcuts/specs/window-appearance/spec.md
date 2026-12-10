# Spec Delta

## Purpose
How cairn's window looks and stays readable and accessible: the translucent backdrop, cairn's own transparency switch, contrast, keyboard focus and accessible names.

## ADDED Requirements

### Requirement: Translucent backdrop independent of the Windows setting
cairn SHALL show a translucent backdrop behind the sidebar, title bar and toolbar whether or not Windows' Transparency effects setting is on, unless cairn's own transparency setting is off.

#### Scenario: Windows transparency off, cairn transparency on
- **WHEN** Windows' Transparency effects is off and `transparency` in cairn's settings is true or missing
- **THEN** content behind cairn's window shows through the sidebar, title bar and toolbar

#### Scenario: Windows transparency on
- **WHEN** Windows' Transparency effects is on and cairn's transparency setting is true or missing
- **THEN** cairn shows the blurred acrylic backdrop

#### Scenario: cairn transparency off
- **WHEN** `transparency` in cairn's settings is false
- **THEN** cairn's window is solid, using the theme's background colour, and nothing behind it shows through

### Requirement: Text stays readable over any backdrop
All text and icons SHALL keep a contrast of at least 4.5:1 for body text and 3:1 for icons and large text against what is drawn behind them, for any backdrop from black to white, in both light and dark mode.

#### Scenario: Bright window behind cairn
- **WHEN** a white window sits behind cairn in dark mode
- **THEN** file names, column headers and sidebar labels still reach at least 4.5:1 contrast

### Requirement: Visible keyboard focus
The control that has keyboard focus SHALL show a visible focus indicator with at least 3:1 contrast against its surroundings.

#### Scenario: Tabbing through controls
- **WHEN** the user presses Tab to move between the address bar, filter box and file list
- **THEN** the focused control shows a focus ring

### Requirement: Every control has an accessible name
Every button, text box, tab and list exposed to Windows accessibility SHALL have a name that says what it does.

#### Scenario: Screen reader on the toolbar
- **WHEN** Windows' accessibility interface lists cairn's controls
- **THEN** back, forward, up, refresh, new tab, close tab and the address bar each have a non-empty name

### Requirement: Status bar
cairn SHALL show a status bar with the number of items, the number selected and their total size, and the active selection mode, if any.

#### Scenario: Selecting files
- **WHEN** the user selects three files totalling 2.4 MB in a folder of 40 items
- **THEN** the status bar reads "40 items", "3 selected" and "2.4 MB"

#### Scenario: Add-to-selection mode
- **WHEN** the user turns on add-to-selection mode
- **THEN** the status bar shows "Add to selection" until the mode ends

### Requirement: Empty and error states
An empty folder, a folder that cannot be read, and a search with no results SHALL each show a short message in the list area instead of a blank list.

#### Scenario: Empty folder
- **WHEN** the user opens a folder with no visible items
- **THEN** the list area says "This folder is empty"
