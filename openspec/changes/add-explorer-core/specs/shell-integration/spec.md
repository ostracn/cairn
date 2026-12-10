# Spec Delta

## Purpose

Gives cairn the same right-click menu and Properties dialog as Windows Explorer, so features from Windows and installed apps work without cairn rebuilding them.

## ADDED Requirements

### Requirement: Windows context menu
The system SHALL show the Windows right-click menu for the selected items, including entries that installed applications add, and SHALL carry out the chosen entry through Windows.

#### Scenario: App menu entry appears
- **WHEN** an app that adds a right-click entry (for example 7-Zip) is installed and the user right-clicks a file
- **THEN** that app's entry is in the menu and choosing it runs it on the file

#### Scenario: Background menu
- **WHEN** the user right-clicks empty space in a folder
- **THEN** the Windows menu for the folder itself is shown (for example New, Paste, Properties)

### Requirement: Properties dialog
The system SHALL open the Windows Properties dialog for the selected item when the user chooses Properties or presses Alt+Enter.

#### Scenario: Show properties
- **WHEN** the user selects a file and presses Alt+Enter
- **THEN** the Windows Properties dialog for that file opens

### Requirement: Listing reflects shell actions
The system SHALL refresh the open folder after a context-menu command completes.

#### Scenario: Extract via context menu
- **WHEN** the user extracts an archive through a context-menu entry into the open folder
- **THEN** the extracted folder appears after the command finishes or the user refreshes
