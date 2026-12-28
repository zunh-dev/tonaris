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

### Requirement: Resume a local copy
The native client SHALL resume from the last committed change in the signed-in account's own collection (FR-09.1).

#### Scenario: Replay after a disconnect
- **WHEN** another device edits two albums while this device is away
- **THEN** both changes appear together when the stream catches up and marks them as made elsewhere

### Requirement: Personal arrangements
The native client SHALL keep the person's preferences and positions in the owned copy (FR-09.2).

#### Scenario: A shared list changes order
- **WHEN** someone arranges a shared list
- **THEN** the order belongs to that person and travels on their own stream

### Requirement: Confirm after applying
The native client SHALL wait for the saved position before marking a write as saved (FR-09.3).

#### Scenario: An answer arrives first
- **WHEN** the server confirms an edit beyond the local cursor
- **THEN** the edit stays pending until the client reaches that position

### Requirement: Conflict review after restart
The native client SHALL keep conflicting edits and their base values until reviewed (FR-09.4).

#### Scenario: Save a reviewed value
- **WHEN** someone chooses their attempted value after restarting
- **THEN** the new request compares against the latest known value

### Requirement: Refusals
The native client SHALL remove a rejected change and keep the person's input (FR-13.2).

#### Scenario: An edit fails
- **WHEN** the server refuses a rename
- **THEN** the old name returns and the person can correct the attempt

### Requirement: Unanswered saves
The native client SHALL distinguish a delayed answer from a refusal (FR-13.3).

#### Scenario: Connection interrupted
- **WHEN** a sent change has no answer after 15 seconds
- **THEN** the person sees an unconfirmed change

### Requirement: Dependent items
The native client SHALL respect dependencies and keep individual results across a restart (FR-13.4).

#### Scenario: A batch partly fails
- **WHEN** creating a folder fails
- **THEN** a dependent list is skipped and an independent success remains saved

### Requirement: Reconcile an edit
The native client SHALL reuse the same mutation identifier after an interruption (FR-13.5).

#### Scenario: A saved answer was lost
- **WHEN** the client restarts after sending an album creation
- **THEN** a retry returns the saved answer without creating another album

### Requirement: Recheck shared access
The native client SHALL keep shared data separate and recheck access after a disconnect (FR-07.19).

#### Scenario: Edit access ends
- **WHEN** a shared list becomes read-only or unavailable
- **THEN** the client stops submitting edits there and hides any content it can no longer read

### Requirement: Artwork storage
The native client SHALL read covers through the signed proxy and limit the local cache (FR-03.4).

#### Scenario: Two rows show one cover
- **WHEN** two rows request the same signed artwork at once
- **THEN** one request supplies both rows

### Requirement: Desktop session lifetime
The desktop client SHALL keep credentials in the operating system's credential store, resume a valid account and clear local account data on sign-out (FR-11.1).

#### Scenario: Another request already refreshed the credentials
- **WHEN** two requests need a new access token together
- **THEN** the app exchanges the refresh token once and both use the same new credentials

#### Scenario: An edit is waiting to send
- **WHEN** the person chooses Sign out
- **THEN** they can keep working or confirm discarding outstanding changes before the account is cleared

#### Scenario: A required update
- **WHEN** the server requires a version newer than the running app
- **THEN** the app shows the required version and a download action before opening the collection

#### Scenario: Explore a demo
- **WHEN** the person launches with `--demo`
- **THEN** they can browse, search and edit the example collection without a network request or access to saved credentials or collections

### Requirement: Desktop agreement
The desktop client SHALL offer Terms and Privacy from welcome and require agreement to the current version before starting sync (FR-11.14).

#### Scenario: New terms
- **WHEN** the account has yet to accept the current version
- **THEN** the person can read the terms, agree and continue or sign out without opening the collection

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
