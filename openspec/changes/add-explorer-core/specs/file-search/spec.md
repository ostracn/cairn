# Spec Delta

## Purpose

Lets the user find files by name, either among what is already on screen or anywhere below the current folder.

## ADDED Requirements

### Requirement: Filter current folder
The system SHALL narrow the listing to entries whose names contain the typed text, ignoring letter case, updating as the user types.

#### Scenario: Instant filter
- **WHEN** the open folder has "report.docx" and "photo.jpg" and the user types "rep" in the filter box
- **THEN** only "report.docx" is shown, and clearing the box shows both again

### Requirement: Recursive name search
The system SHALL search all folders below the current folder for names containing the query, ignoring letter case, and SHALL show results as they are found, each with its folder path.

#### Scenario: Find a nested file
- **WHEN** "notes.md" is three folders below the current folder and the user searches for "notes"
- **THEN** "notes.md" appears in the results with the folder it is in

#### Scenario: Open a result
- **WHEN** the user double-clicks a search result
- **THEN** it opens the same way it would from a folder listing

### Requirement: Search can be cancelled and stays responsive
The system SHALL keep the window responsive during a search and SHALL stop the search when the user cancels it, starts a new one, or leaves the folder.

#### Scenario: Cancel a long search
- **WHEN** a search under C:\ is running and the user presses Escape
- **THEN** the search stops and the results found so far stay visible

### Requirement: Unreadable folders do not stop the search
The system SHALL skip folders it cannot read during a recursive search and SHALL report how many were skipped.

#### Scenario: Access denied folder
- **WHEN** the search reaches a folder the user cannot read
- **THEN** the search continues with the other folders and the result summary counts one skipped folder

### Requirement: Search does not follow links into loops
The system SHALL NOT follow symbolic links or junctions during a recursive search.

#### Scenario: Junction loop
- **WHEN** a folder contains a junction pointing to its own parent
- **THEN** the search finishes and lists each real file once
