## ADDED Requirements

### Requirement: Navigate in order

Folder cards and rows SHALL open the same branch as the tree. (FR-01.3)

#### Scenario: Navigate in order in the workspace

- **WHEN** a person enters a child
- **THEN** the path includes the parent and the open child

### Requirement: Common album

The client SHALL read the current album record for each membership. (FR-01.6)

#### Scenario: Common album in the workspace

- **WHEN** an album in two lists changes
- **THEN** both display the new information

### Requirement: Unique entry

Each membership SHALL appear once. (FR-01.7)

#### Scenario: Unique entry in the workspace

- **WHEN** a person changes grouping
- **THEN** no entry repeats

### Requirement: Membership independence

Display and reorder commands SHALL leave the collection intact. (FR-01.8)

#### Scenario: Membership independence in the workspace

- **WHEN** a person rearranges a list
- **THEN** no album or membership changes

### Requirement: Browse Unsorted

Unsorted SHALL show saved albums without memberships. (FR-01.9)

#### Scenario: Browse Unsorted in the workspace

- **WHEN** the first membership appears
- **THEN** the album leaves Unsorted

### Requirement: Keep layout

Rows and Grid SHALL work in View and Edit. (FR-04.1)

#### Scenario: Keep layout in the workspace

- **WHEN** a person enters Edit
- **THEN** the current layout remains in place

### Requirement: Personal controls

Personal display controls SHALL work independently of content permissions. (FR-04.2)

#### Scenario: Personal controls in the workspace

- **WHEN** a viewer opens Display
- **THEN** the options apply to that viewer

### Requirement: Gatefold and Panorama

Lists and Unsorted SHALL offer a navigable single sleeve in display order. Panorama SHALL save cover, focus and color choices with their starting values. (FR-04.3)

#### Scenario: Gatefold and Panorama in the workspace

- **WHEN** the chosen image leaves a list
- **THEN** the first available cover replaces it

### Requirement: Keep list context

Gatefold SHALL keep the wide editable list column. (FR-04.4)

#### Scenario: Keep list context in the workspace

- **WHEN** a person changes the active cover
- **THEN** the tree and column remain available

### Requirement: Available orders

Lists SHALL offer Year, Name and Manual. Containers SHALL offer Name, Created and Manual. (FR-05.1)

#### Scenario: Available orders in the workspace

- **WHEN** a person selects Manual
- **THEN** direction disappears

### Requirement: Personal choices

The client SHALL save choices and positions with their prior values. (FR-05.2)

#### Scenario: Personal choices in the workspace

- **WHEN** a person drags or uses the keyboard to move one item
- **THEN** both paths plan the same fractional keys

### Requirement: Arrange Collection

The root SHALL support folder order and layout. (FR-05.3)

#### Scenario: Arrange Collection in the workspace

- **WHEN** a person chooses Rows
- **THEN** immediate children appear in rows

### Requirement: Arrange Unsorted

Unsorted SHALL support list display options. (FR-05.4)

#### Scenario: Arrange Unsorted in the workspace

- **WHEN** a new unplaced album enters Unsorted
- **THEN** it leads the unplaced albums in manual order

### Requirement: Sort by recording

Year SHALL prefer the recording start. (FR-05.5)

#### Scenario: Sort by recording in the workspace

- **WHEN** recording and release differ
- **THEN** the recording determines the order

### Requirement: Show year fallback

Year SHALL use original year when recording year is missing. (FR-05.6)

#### Scenario: Show year fallback in the workspace

- **WHEN** a live album lacks recording year
- **THEN** the display identifies the release year fallback

### Requirement: Release sections

The client SHALL skip empty release groups. (FR-05.7)

#### Scenario: Release sections in the workspace

- **WHEN** a list contains only singles and albums
- **THEN** Albums precedes Singles

### Requirement: Shared arrangement across groups

Grouped moves SHALL stay within their group in the same underlying order. (FR-05.8)

#### Scenario: Shared arrangement across groups in the workspace

- **WHEN** a person turns grouping off
- **THEN** the manual keys still apply

### Requirement: Assign live albums

Live SHALL take precedence over other release types. (FR-05.9)

#### Scenario: Assign live albums in the workspace

- **WHEN** a live EP appears in a grouped list
- **THEN** it appears only in Live
