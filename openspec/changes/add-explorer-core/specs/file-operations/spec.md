# Spec Delta

## Purpose

Lets the user open, create, rename, copy, move and delete files and folders safely, with the same rules and dialogs as Windows itself.

## ADDED Requirements

### Requirement: Open items
The system SHALL open a folder inside cairn and SHALL open a file with its Windows default application when the user double-clicks it or presses Enter.

#### Scenario: Open a document
- **WHEN** the user double-clicks a .txt file
- **THEN** the file opens in the user's default app for .txt files

#### Scenario: Open a folder
- **WHEN** the user presses Enter on a selected folder
- **THEN** cairn shows that folder's contents

### Requirement: Selection
The system SHALL support selecting one item by click, a range with Shift+click, toggling items with Ctrl+click, and all items with Ctrl+A, and operations SHALL apply to every selected item.

#### Scenario: Multi-select delete
- **WHEN** the user Ctrl+clicks three files and presses Delete
- **THEN** all three files are sent to the Recycle Bin

### Requirement: New folder
The system SHALL create a new folder in the open folder with a name that does not clash with an existing entry, and SHALL start renaming it.

#### Scenario: Name clash
- **WHEN** the folder already contains "New folder" and the user creates a new folder
- **THEN** the new folder is named "New folder (2)" and its name is ready to edit

### Requirement: Rename
The system SHALL rename the selected item when the user presses F2 or chooses Rename, and SHALL reject names Windows does not allow, showing the reason.

#### Scenario: Valid rename
- **WHEN** the user renames "a.txt" to "b.txt"
- **THEN** the file is named "b.txt" on disk and in the listing

#### Scenario: Invalid name
- **WHEN** the user enters a name containing a character such as ":" or a reserved name such as "CON"
- **THEN** the rename is refused with a message and the file keeps its old name

### Requirement: Copy, cut and paste
The system SHALL copy or move selected items with Ctrl+C / Ctrl+X and Ctrl+V, using the Windows clipboard so items copied in Windows Explorer can be pasted in cairn and the other way around.

#### Scenario: Copy within cairn
- **WHEN** the user copies a file, opens another folder and pastes
- **THEN** a copy of the file exists in the second folder and the original is unchanged

#### Scenario: Paste from Windows Explorer
- **WHEN** the user copies a file in Windows Explorer and pastes in a cairn folder
- **THEN** the file is copied into that folder

#### Scenario: Cut and paste moves
- **WHEN** the user cuts a file and pastes it in another folder
- **THEN** the file exists only in the new folder

### Requirement: Conflicts never silently overwrite
The system SHALL NOT overwrite an existing item during copy, move or rename without the user choosing to, and SHALL use the Windows conflict dialog to ask.

#### Scenario: Paste onto an existing name
- **WHEN** the user pastes "a.txt" into a folder that already has "a.txt"
- **THEN** Windows asks whether to replace, skip or keep both, and nothing is overwritten until the user chooses

### Requirement: Long operations show progress
The system SHALL show progress for copy, move and delete operations that take more than a moment, and SHALL let the user cancel them, without freezing the cairn window.

#### Scenario: Large copy
- **WHEN** the user pastes a 5 GB folder
- **THEN** a progress window with a cancel button appears and the cairn window keeps responding

### Requirement: Delete
The system SHALL send deleted items to the Recycle Bin by default, and SHALL delete permanently only on Shift+Delete after the user confirms.

#### Scenario: Delete to Recycle Bin
- **WHEN** the user selects a file and presses Delete
- **THEN** the file is moved to the Recycle Bin and can be restored from there

#### Scenario: Permanent delete needs confirmation
- **WHEN** the user presses Shift+Delete on a file
- **THEN** a confirmation is shown, and the file is removed for good only if the user confirms

### Requirement: Undo
The system SHALL undo the last rename, copy, move or delete-to-Recycle-Bin that cairn performed when the user presses Ctrl+Z, where Windows can undo it.

#### Scenario: Undo a rename
- **WHEN** the user renames "a.txt" to "b.txt" and presses Ctrl+Z
- **THEN** the file is named "a.txt" again

### Requirement: Errors are reported, not hidden
The system SHALL show a message naming the item and the reason when any file operation fails, and SHALL leave the listing matching what is on disk.

#### Scenario: File in use
- **WHEN** the user tries to delete a file another program has locked
- **THEN** a message says the file is in use and the file stays in the listing
