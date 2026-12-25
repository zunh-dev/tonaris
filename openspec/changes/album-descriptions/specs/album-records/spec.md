## ADDED Requirements

### Requirement: The album panel shows one description across lists

Tonaris SHALL keep one optional description on each album, visible to everyone who can view the album. Owners and authorized editors SHALL be able to set or clear it from the album panel or through a Manage collection connection (FR-03.5, FR-07.12, FR-07.19, FR-10.4). The editor SHALL explain visibility before saving.

#### Scenario: An album leaves its last list
- **WHEN** a person saves a description in Edit and removes the album from both lists it belongs to
- **THEN** the panel in Unsorted shows the same formatted text

#### Scenario: A viewer opens a shared album
- **WHEN** a viewer opens an album in a shared list
- **THEN** they can read its description without controls to change it

#### Scenario: The connection drops during an edit
- **WHEN** a person has typed an unsaved description and the connection drops
- **THEN** the panel keeps the draft until editing can resume

#### Scenario: A stale edit arrives
- **WHEN** a second editor saves against a description that changed
- **THEN** the saved text remains and the second edit is reported as a conflict (FR-09.4)

#### Scenario: A description is cleared
- **WHEN** an authorized writer clears the description
- **THEN** the empty section disappears from View everywhere

#### Scenario: The collector exports an album
- **WHEN** a collector downloads the collection
- **THEN** the export includes the album description in the data and the readable rendering (FR-08.3)
