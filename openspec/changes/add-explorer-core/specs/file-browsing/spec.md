# Spec Delta

## Purpose

Lets the user move around the file system and see what each folder contains, quickly, even in very large folders.

## ADDED Requirements

### Requirement: Folder listing
The system SHALL list every entry of the open folder with its name, type (folder or file extension), size for files, and last-modified time.

#### Scenario: Open a folder
- **WHEN** the user opens a folder containing files and subfolders
- **THEN** each entry appears once with its name, type, size (files only) and modified time

#### Scenario: Folder cannot be read
- **WHEN** the user opens a folder they have no permission to read
- **THEN** the system shows an error message naming the folder and stays on the previous folder

### Requirement: Large folders stay responsive
The system SHALL keep the window responsive while a folder is being read, and SHALL render only the rows that are visible.

#### Scenario: Folder with 100,000 files
- **WHEN** the user opens a folder containing 100,000 files
- **THEN** the window keeps responding to input while the listing loads, and scrolling stays smooth once it is shown

### Requirement: Sorting
The system SHALL sort the listing by name, type, size or modified time, ascending or descending, with folders listed before files. Name sorting SHALL compare names case-insensitively and number-aware, so "file2" sorts before "file10".

#### Scenario: Sort by size
- **WHEN** the user clicks the Size column header
- **THEN** folders come first, then files from smallest to largest; clicking again reverses the file order

#### Scenario: Number-aware names
- **WHEN** a folder contains file1, file2 and file10, sorted by name ascending
- **THEN** they appear in the order file1, file2, file10

### Requirement: Navigation
The system SHALL let the user go back, forward and up one level, type or paste a path into an address bar, and jump to drives and known folders (Desktop, Documents, Downloads, Pictures, Music, Videos, Home) from a sidebar.

#### Scenario: Back and forward
- **WHEN** the user opens folder A, then folder B, then presses Back
- **THEN** folder A is shown, and Forward returns to folder B

#### Scenario: Typed path
- **WHEN** the user types an existing folder path into the address bar and presses Enter
- **THEN** that folder opens

#### Scenario: Typed path does not exist
- **WHEN** the user types a path that does not exist and presses Enter
- **THEN** an error is shown and the current folder stays open

### Requirement: Hidden items
The system SHALL hide entries with the Windows hidden or system attribute by default, and SHALL show them when the user turns on "Show hidden items".

#### Scenario: Toggle hidden items
- **WHEN** a folder contains a hidden file and the user turns on "Show hidden items"
- **THEN** the hidden file appears in the listing

### Requirement: Tabs
The system SHALL support several tabs, each with its own folder and back/forward history.

#### Scenario: Independent tabs
- **WHEN** the user opens a new tab and navigates it to another folder
- **THEN** switching back to the first tab shows its original folder and history

### Requirement: Manual refresh
The system SHALL reload the open folder when the user presses F5 or chooses Refresh, and after any file operation cairn performs in that folder.

#### Scenario: Refresh after outside change
- **WHEN** another program creates a file in the open folder and the user presses F5
- **THEN** the new file appears in the listing

### Requirement: Keyboard navigation
The system SHALL let the user move through the listing with the keyboard: Up/Down, Home/End and PageUp/PageDown move the selection, Shift with those keys extends it, Enter opens and Backspace goes up one level.

#### Scenario: Arrow keys
- **WHEN** the listing has focus with the first item selected and the user presses Down twice
- **THEN** the third item is selected

### Requirement: Follows Windows appearance
The system SHALL use light or dark colours to match the Windows app mode setting and SHALL use the Windows accent colour for selection.

#### Scenario: Dark mode
- **WHEN** Windows is set to dark app mode and cairn starts
- **THEN** cairn shows dark colours
