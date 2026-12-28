# desktop-app Specification

## Purpose

Define the native Tonaris window and interaction patterns for browsing and editing a collection on macOS and Linux.

## Requirements

### Requirement: Native window and keyboard focus
The native workspace SHALL keep its toolbar at a fixed height, use semantic dark colors and route keyboard actions through the active control (Q-02, Q-10).

#### Scenario: Editing a title
- **WHEN** someone types J in an album title while a sync notice appears
- **THEN** the title receives the character, the selected album stays put and the toolbar keeps its height.

### Requirement: Collection navigation
The sidebar SHALL show a person's location and let them navigate the collection hierarchy with the pointer or keyboard (FR-01.3).

#### Scenario: Deep folder
- **WHEN** a person reopens a list in a nested folder
- **THEN** the tree reveals the active list and the path exposes its ancestors.

### Requirement: Viewing and editing
The workspace SHALL distinguish View from Edit and preserve the chosen layout across mode changes (FR-04.1).

#### Scenario: Edit in Grid
- **WHEN** the owner enters Edit from Grid
- **THEN** the selected album stays visible in Grid and its editing controls become available.

### Requirement: Album browsing
Lists and Unsorted SHALL offer Rows, Grid and Gatefold, with a live selector in Gatefold (FR-04.3).

#### Scenario: Far end of a long list
- **WHEN** someone scrubs to the last position in Gatefold
- **THEN** the title, cover, position and service links refer to the same album in the displayed order.

### Requirement: List inspector
An editable list SHALL keep a resizable panel in View and Edit at widths from 1100 logical pixels (FR-04.4).

#### Scenario: Album details
- **WHEN** a person opens and closes an album from a wide list
- **THEN** the list statistics return in the same column without moving the grid.

### Requirement: Collection map
The desktop map SHALL show the owned tree, with a searchable folder view and an optional list layer (FR-04.5).

#### Scenario: Focus on a branch
- **WHEN** someone selects a folder and goes Back
- **THEN** the previous map returns at its prior position and scale.

### Requirement: Display options
The display popover SHALL show the sort and direction available at the current location (FR-05.1).

#### Scenario: Manual arrangement
- **WHEN** a person switches a list to manual order
- **THEN** the list exposes reorder controls and hides directions that do not apply.

### Requirement: Link capture
Add albums SHALL show the destination and preserve each submitted link through review (FR-02.1).

#### Scenario: Match needed
- **WHEN** one item in a batch needs a choice
- **THEN** the person can review its candidates while other items retain their outcomes.

### Requirement: Shared workspace
The native workspace SHALL identify the owner and distinguish editing a share from managing access (FR-07.19).

#### Scenario: Can edit
- **WHEN** an editor opens someone else's shared list
- **THEN** the owner and role appear alongside editing tools and the editor cannot change sharing.

### Requirement: Visible save state
The workspace SHALL distinguish queued, pending, unconfirmed, failed and confirmed edits (FR-09.3).

#### Scenario: Offline edit
- **WHEN** someone changes an owned album offline
- **THEN** the field and sync indicator show that the change still awaits the server.

### Requirement: Approval review
The approvals view SHALL name the affected items, sharing effects, recoverability and expiry before a decision (FR-10.6).

#### Scenario: Expired request
- **WHEN** the review expires while open
- **THEN** the review indicates expiry and disables approval.

### Requirement: Native sign-in
The welcome screen SHALL direct sign-in to the system browser and offer cancellation and retry (FR-11.1).

#### Scenario: Cancelled sign-in
- **WHEN** a person cancels before the browser returns
- **THEN** the welcome screen offers sign-in again and reveals no collection.

### Requirement: Quick search
The workspace SHALL expose quick search with a visible control and the platform shortcut (FR-12.2).

#### Scenario: Returning to a draft
- **WHEN** a person opens the palette from a field and dismisses it
- **THEN** focus and the unfinished text return to the field.

### Requirement: Batch recovery
The batch report SHALL preserve outcomes and allow retry of eligible items without repeating confirmed changes (FR-13.5).

#### Scenario: Retry a partial failure
- **WHEN** someone retries a failed link beside a completed one
- **THEN** the original report updates that link and keeps the completed entry intact.

### Requirement: Minimum desktop version
Before sign-in the desktop app SHALL be able to read the minimum supported version from the API (FR-11.1, TS-09).

#### Scenario: No minimum
- **WHEN** the server has no minimum desktop version
- **THEN** the public version check returns a null minimum

#### Scenario: Required update
- **WHEN** the operator sets a minimum desktop version
- **THEN** the public version check returns that version

### Requirement: Read newer collections
Native clients SHALL preserve unfamiliar changes and values when reading the sync contract and retain the status and detail of an unrecognized error (FR-09.1, FR-13.5, TS-09).

#### Scenario: An additive change
- **WHEN** a collection contains a new icon and the stream adds an entity the client does not know
- **THEN** the client displays the kind's default symbol and retains the unknown change

### Requirement: Local search
Native searches SHALL use the web client's name keys, Latin spellings and result order (FR-12).

#### Scenario: Alternate spelling
- **WHEN** a person searches a local copy with another spelling of an artist
- **THEN** matches appear in the same order as the shared search examples

### Requirement: Personal order on desktop
Native clients SHALL honor personal sorting and grouping and use compatible manual position keys (FR-05.2).

#### Scenario: Partial manual order
- **WHEN** only some albums have position keys
- **THEN** ordered albums come first and the others keep the fallback order

### Requirement: Local hierarchy
The desktop client SHALL check moves for cycles and excessive depth, inherit branch colors and keep icon overrides local (FR-01).

#### Scenario: Moving a subtree
- **WHEN** moving a folder would put one of its descendants past the depth limit
- **THEN** the client refuses the move

### Requirement: Album entry
The desktop client SHALL check required album fields and import limits and recognize supported service links (FR-02.6, FR-02.13).

#### Scenario: Import with missing credit
- **WHEN** a person imports a row with an empty artist credit
- **THEN** the row is invalid

### Requirement: Description links
Native descriptions SHALL allow only HTTP and HTTPS destinations (FR-03.5).

#### Scenario: Other schemes
- **WHEN** a description contains a script URL
- **THEN** it cannot open as a link
