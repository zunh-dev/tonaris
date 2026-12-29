## ADDED Requirements

### Requirement: Create in a desktop folder

The desktop app SHALL offer folders and lists at the root and in active folders within the depth and count limits. (FR-01.1)

#### Scenario: Create in a desktop folder in the workspace

- **WHEN** a person creates a list inside a folder
- **THEN** the list appears under that folder

### Requirement: Validate desktop siblings

The client SHALL check names across both kinds. (FR-01.2)

#### Scenario: Validate desktop siblings in the workspace

- **WHEN** a folder uses the name of a sibling list
- **THEN** the form keeps the name and explains the collision

### Requirement: Rename in the workspace

The client SHALL allow renaming either kind. (FR-01.3)

#### Scenario: Rename in the workspace in the workspace

- **WHEN** an owner renames a list
- **THEN** the path updates

### Requirement: Move a branch on desktop

A move SHALL reject cycles and depth overflow. (FR-01.4)

#### Scenario: Move a branch on desktop in the workspace

- **WHEN** a folder is dropped on its descendant
- **THEN** no move goes to the server

### Requirement: Relocate a desktop list

The client SHALL move a list without recreating it. (FR-01.5)

#### Scenario: Relocate a desktop list in the workspace

- **WHEN** a person moves a list to the root
- **THEN** the move keeps its identity

### Requirement: Keep albums when removing containers

Desktop deletion SHALL leave the albums in the collection. (FR-01.10)

#### Scenario: Keep albums when removing containers in the workspace

- **WHEN** the last list containing an album goes to Trash
- **THEN** the album appears in Unsorted

### Requirement: Confirm deleting a desktop folder

Deletion SHALL explain the hierarchy, sharing and remaining albums. (FR-01.11)

#### Scenario: Confirm deleting a desktop folder in the workspace

- **WHEN** the owner asks to delete a folder
- **THEN** the dialog names it and counts its descendants

### Requirement: Browse desktop Trash

Trash SHALL list the owner’s units with deletion and expiry dates. (FR-01.12)

#### Scenario: Browse desktop Trash in the workspace

- **WHEN** the owner opens Trash
- **THEN** the deleted items appear outside the regular tree

### Requirement: Restore a whole desktop branch

The client SHALL act on a whole unit. (FR-01.13)

#### Scenario: Restore a whole desktop branch in the workspace

- **WHEN** a folder includes a list
- **THEN** recovery includes that list

### Requirement: Explain skipped memberships

The app SHALL show why entries were skipped. (FR-01.14)

#### Scenario: Explain skipped memberships in the workspace

- **WHEN** a recovered list had a permanently deleted album
- **THEN** the result identifies the missing album

### Requirement: Choose a recovery destination

The app SHALL ask for a replacement parent when the original is gone. (FR-01.15)

#### Scenario: Choose a recovery destination in the workspace

- **WHEN** the original parent is in Trash
- **THEN** restoring requires a destination

### Requirement: Resolve a desktop name collision

The client SHALL ask for a name or destination on a collision. (FR-01.16)

#### Scenario: Resolve a desktop name collision in the workspace

- **WHEN** the person cancels
- **THEN** the original unit remains in Trash

### Requirement: Show desktop retention

Desktop Trash SHALL show the server’s 30-day expiry. (FR-01.17)

#### Scenario: Show desktop retention in the workspace

- **WHEN** a person views a unit
- **THEN** the person can see when it expires

### Requirement: Confirm desktop purge

The dialog SHALL confirm irreversible removal and send at most 5,000 units at once. (FR-01.18)

#### Scenario: Confirm desktop purge in the workspace

- **WHEN** a person clears 5,001 units
- **THEN** the client sends two commands after confirmation

### Requirement: Edit desktop colors

The palette SHALL show eight colors and inherited color. (FR-01.19)

#### Scenario: Edit desktop colors in the workspace

- **WHEN** a person clears the local color
- **THEN** the nearest parent color appears

### Requirement: Pick desktop icons

The client SHALL filter all 120 symbols and suggest icons from the path. (FR-01.20)

#### Scenario: Pick desktop icons in the workspace

- **WHEN** a person searches by genre
- **THEN** the picker uses the same matches as the web app

### Requirement: Edit container descriptions on desktop

The form SHALL support Markdown descriptions. (FR-03.5)

#### Scenario: Edit container descriptions on desktop in the workspace

- **WHEN** a person saves text
- **THEN** the change uses container.describe

### Requirement: Preview a desktop move

A move SHALL preview changed access. (FR-07.9)

#### Scenario: Preview a desktop move in the workspace

- **WHEN** the destination is shared
- **THEN** the preview identifies new audiences for the owner

### Requirement: Show resumed access

Desktop recovery SHALL preview inherited and direct sharing. (FR-07.10)

#### Scenario: Show resumed access in the workspace

- **WHEN** a direct grant remains
- **THEN** the preview explains that it resumes

### Requirement: Explain desktop visibility changes

The app SHALL inform the owner before applying changes to sharing. (FR-07.14)

#### Scenario: Explain desktop visibility changes in the workspace

- **WHEN** a move expands access
- **THEN** the owner sees the effect before confirming

### Requirement: Confirm desktop album deletion

The confirmation SHALL cover the whole collection. (FR-14.1)

#### Scenario: Confirm desktop album deletion in the workspace

- **WHEN** the owner cancels deletion
- **THEN** all memberships remain

### Requirement: Recover an album on desktop

The app SHALL report unavailable lists. (FR-14.2)

#### Scenario: Recover an album on desktop in the workspace

- **WHEN** a former list was deleted
- **THEN** the skipped membership appears in the result

### Requirement: Resolve a desktop release conflict

Recovery SHALL stop for a duplicate and preserve both records by default. (FR-14.3)

#### Scenario: Resolve a desktop release conflict in the workspace

- **WHEN** a matching active album exists
- **THEN** deleting it requires separate confirmation

### Requirement: Report desktop reactivation

The client SHALL distinguish recovery by capture. (FR-14.4)

#### Scenario: Report desktop reactivation in the workspace

- **WHEN** the server reuses a trashed album
- **THEN** the client reports its restoration

### Requirement: Remove trashed albums on desktop

The client SHALL confirm permanent deletion of album units. (FR-14.5)

#### Scenario: Remove trashed albums on desktop in the workspace

- **WHEN** the owner declines
- **THEN** the album remains recoverable
