## ADDED Requirements

### Requirement: Remember the desktop tree

The desktop SHALL show the recursive tree at the saved width and retain its expanded folders on this device (FR-01.1, DS-133).

#### Scenario: Hide and reopen the sidebar

- **WHEN** a person reopens the sidebar after expanding a deep folder
- **THEN** the same branch is open and the tree keeps its scroll position

### Requirement: Identify a location by its path

The path SHALL identify each parent of an accessible item, including items with identical names in different folders (FR-01.2).

#### Scenario: Names repeat

- **WHEN** two folders each contain a list named Jazz
- **THEN** the path menu for each Jazz names the correct folder

### Requirement: Return to a desktop location

The desktop SHALL retain accessible locations by identity across Back, Forward and restart, with separate key contexts for navigation, inputs and dialogs (FR-01.3).

#### Scenario: Access ends

- **WHEN** the saved destination is gone or no longer accessible
- **THEN** the app opens Collection and omits inaccessible paths

#### Scenario: Move the text cursor

- **WHEN** a person presses Left inside search
- **THEN** the folder stays open and navigation stays on the current view

### Requirement: Show inherited sidebar colors

The sidebar SHALL use the nearest container color for a symbol (FR-01.19).

#### Scenario: List inherits its folder color

- **WHEN** a list with no color lives under a blue folder
- **THEN** its symbol is blue

### Requirement: Show the selected container symbol

The desktop SHALL use the container's own drawing or its kind symbol for a missing or unknown drawing (FR-01.20).

#### Scenario: Newer icon

- **WHEN** the desktop reads a list with an unknown icon name
- **THEN** the list symbol appears in the tree

### Requirement: Access to desktop legal notices

The desktop SHALL keep Terms and Privacy available from the profile menu (FR-11.14).

#### Scenario: Open terms while browsing

- **WHEN** a signed-in person chooses Terms from the profile menu
- **THEN** the terms open in the browser without changing the current view
