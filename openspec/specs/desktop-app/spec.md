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
An editable list SHALL reserve a resizable panel in View and Edit from 1100 logical pixels by default, allow hiding and restoring it from the toolbar with that choice remembered on this device, and show on-demand details as an overlay while hidden (FR-04.4, #768).

#### Scenario: Album details
- **WHEN** a person opens and closes an album from a wide list
- **THEN** the list statistics return in the same column without moving the grid.

#### Scenario: Hidden wide panel
- **WHEN** a person hides the wide list panel from the toolbar and opens then closes an album
- **THEN** the album opens in an overlay without moving the grid and closing returns to the hidden panel.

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

Gatefold SHALL keep the wide editable list column when shown. (FR-04.4, #768)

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

### Requirement: Required album fields

A native album edit SHALL require title, artist and at least one original or recording year. (FR-02.6)

#### Scenario: Required album fields in the workspace

- **WHEN** the end precedes the recording start
- **THEN** the form keeps the input and explains the error

### Requirement: Editable release history

The editor SHALL keep release type, Live, original year and recording range independent. (FR-02.8)

#### Scenario: Editable release history in the workspace

- **WHEN** Live changes
- **THEN** both recording years stay intact

### Requirement: Edit the record

Native editors SHALL update the shared album and its list memberships. (FR-03.1)

#### Scenario: Edit the record in the workspace

- **WHEN** a person removes the last membership
- **THEN** the album appears in Unsorted

### Requirement: Save corrections

A form SHALL send only changed fields against their starting values. (FR-03.2)

#### Scenario: Save corrections in the workspace

- **WHEN** another device edits the same title
- **THEN** the original title remains the base of the pending edit

### Requirement: Protect existing information

A local correction SHALL leave unrelated information alone. (FR-03.3)

#### Scenario: Protect existing information in the workspace

- **WHEN** a person updates the artwork
- **THEN** no other metadata is submitted

### Requirement: Select cover art

The client SHALL accept HTTPS artwork URLs and show up to eight signed Cover Art Archive results. (FR-03.4)

#### Scenario: Select cover art in the workspace

- **WHEN** the person cancels selection
- **THEN** the current cover stays in place

### Requirement: Native Markdown

The inspector SHALL render simple Markdown as native text and web links. (FR-03.5)

#### Scenario: Native Markdown in the workspace

- **WHEN** a description contains HTML
- **THEN** the markup appears as text

### Requirement: Inspector mode

View SHALL show details and Edit SHALL enable controls. (FR-04.1)

#### Scenario: Inspector mode in the workspace

- **WHEN** an owner switches modes
- **THEN** the album remains selected

### Requirement: Protect edits

The client SHALL preserve invalid input and respect permissions. (FR-04.2)

#### Scenario: Protect edits in the workspace

- **WHEN** a viewer opens a shared album
- **THEN** no content editor is available

### Requirement: Inspect from Gatefold

The person SHALL be able to open the focused record from Gatefold. (FR-04.3)

#### Scenario: Inspect from Gatefold in the workspace

- **WHEN** the active sleeve opens
- **THEN** its album fills the inspector

### Requirement: List statistics and review

The wide column SHALL retain its width across album changes and support decade jumps, review and last opened. (FR-04.4)

#### Scenario: List statistics and review in the workspace

- **WHEN** a person chooses a decade
- **THEN** the first matching album in display order is revealed

### Requirement: External opening

The client SHALL hand playback to the selected service. (FR-06.1)

#### Scenario: External opening in the workspace

- **WHEN** a service opens
- **THEN** the collection remains unchanged

### Requirement: Validate service links

Native editing SHALL allow up to one link per service, including playlists. (FR-06.2)

#### Scenario: Validate service links in the workspace

- **WHEN** the service rejects the pasted format locally
- **THEN** the editor keeps the input and identifies the field

### Requirement: Service visibility

Fields SHALL respect service order and hide only unused empty fields. (FR-06.3)

#### Scenario: Service visibility in the workspace

- **WHEN** a hidden service has a link
- **THEN** the link remains visible

### Requirement: Explicit replacements

The editor SHALL require an explicit save to replace an existing link. (FR-06.4)

#### Scenario: Explicit replacements in the workspace

- **WHEN** a different URL is pasted
- **THEN** the prior URL remains the base

### Requirement: Choose every time

The service chooser SHALL wait for a selection. (FR-06.5)

#### Scenario: Choose every time in the workspace

- **WHEN** a person opens the chooser
- **THEN** no service launches automatically

### Requirement: Same service fallback

Opening SHALL follow the account target, using the web for YouTube Music. (FR-06.6)

#### Scenario: Same service fallback in the workspace

- **WHEN** an app launch fails
- **THEN** the person can open the same canonical URL in the browser

### Requirement: Capture links on desktop

The desktop client SHALL accept supported streaming links. (FR-02.1)

#### Scenario: Capture links on desktop in the workspace

- **WHEN** a person pastes an album link onto a list
- **THEN** Add albums opens with the pasted link

### Requirement: Destination choice

The dialog SHALL allow changing the active destination. (FR-02.2)

#### Scenario: Destination choice in the workspace

- **WHEN** a person picks Unsorted
- **THEN** the new album has no list membership

### Requirement: Resolve track links

The client SHALL use server resolution for tracks. (FR-02.3)

#### Scenario: Resolve track links in the workspace

- **WHEN** a link names a track
- **THEN** capture identifies its release

### Requirement: Manual desktop entry

The dialog SHALL support manual entry with optional artwork, service links and custom fields. (FR-02.4)

#### Scenario: Manual desktop entry in the workspace

- **WHEN** a person has no streaming URL
- **THEN** they can still add an album

### Requirement: Preserve lookup attempts

The client SHALL retain unresolved links through a restart. (FR-02.5)

#### Scenario: Preserve lookup attempts in the workspace

- **WHEN** a lookup needs more details
- **THEN** the person can resume the same request

### Requirement: Validate new albums

The client SHALL check required album metadata before saving. (FR-02.6)

#### Scenario: Validate new albums in the workspace

- **WHEN** both years are blank
- **THEN** the person sees the requirement

### Requirement: Record chronology

The dialog SHALL allow recording dates independent of Live. (FR-02.8)

#### Scenario: Record chronology in the workspace

- **WHEN** a range ends before its start
- **THEN** the dialog keeps the input and identifies the error

### Requirement: Reuse a match

The client SHALL report when the server reuses a saved album. (FR-02.9)

#### Scenario: Reuse a match in the workspace

- **WHEN** membership already exists
- **THEN** the person sees that the album was in the list

### Requirement: Resolve ambiguous captures

The client SHALL offer the server’s candidates or manual details. (FR-02.10)

#### Scenario: Resolve ambiguous captures in the workspace

- **WHEN** a person declines the candidates
- **THEN** manual entry keeps the original link

### Requirement: Native capture batch

The dialog SHALL support up to 200 links and show progress. (FR-02.11)

#### Scenario: Native capture batch in the workspace

- **WHEN** a lookup finishes
- **THEN** the counter reflects its result

### Requirement: Release identity

The client SHALL submit the selected release group for a match. (FR-02.12)

#### Scenario: Release identity in the workspace

- **WHEN** the person picks a candidate
- **THEN** capture resumes with that group

### Requirement: Import album lists on desktop

The client SHALL validate a whole document before showing selectable albums. (FR-02.13)

#### Scenario: Import album lists on desktop in the workspace

- **WHEN** one record fails
- **THEN** the person sees which one and no albums are added

### Requirement: Report capture items

The client SHALL keep each decision with its original report. (FR-13.4)

#### Scenario: Report capture items in the workspace

- **WHEN** a person answers a prompt
- **THEN** the replacement occupies the original place

### Requirement: Report restoration

The client SHALL distinguish restored albums from new ones. (FR-14.4)

#### Scenario: Report restoration in the workspace

- **WHEN** a match was in Trash
- **THEN** the result identifies the restoration

### Requirement: Capacity on desktop

The client SHALL respect the account’s album limit. (FR-15.1)

#### Scenario: Capacity on desktop in the workspace

- **WHEN** the API rejects a new album for capacity
- **THEN** the client reports the refusal

### Requirement: Count records once

The client SHALL use the server count that includes Trash. (FR-15.2)

#### Scenario: Count records once in the workspace

- **WHEN** an album has multiple memberships
- **THEN** a new membership consumes no album slot

### Requirement: Allow reuse at capacity

The client SHALL leave capture available when a match may reuse an album. (FR-15.3)

#### Scenario: Allow reuse at capacity in the workspace

- **WHEN** an existing album is matched at the limit
- **THEN** the server can add its membership

### Requirement: Bound requests

The client SHALL enforce batch size and report rate limits. (FR-15.4)

#### Scenario: Bound requests in the workspace

- **WHEN** a paste exceeds 200 items
- **THEN** the client asks for a smaller batch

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

Trash SHALL list the owner's units with deletion dates, expiry dates and former folders, and SHALL filter visible units by name in memory. (FR-01.12, DS-139)

#### Scenario: Browse desktop Trash in the workspace

- **WHEN** the owner opens Trash
- **THEN** the deleted items appear outside the regular tree with their former folder or Trash parent

#### Scenario: Filter desktop Trash by name

- **WHEN** the owner enters a search term in Trash
- **THEN** only matching units remain visible and hidden units are cleared from selection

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

The client SHALL filter all 120 symbols, suggest icons from the path, let people browse by genre and mark suggestions already used nearby. (FR-01.20, DS-139)

#### Scenario: Pick desktop icons in the workspace

- **WHEN** a person searches by genre
- **THEN** the picker uses the same matches as the web app

#### Scenario: Escape leaves genre browsing before closing the picker

- **WHEN** a person opens Browse by genre, tabs onto a shelf button and presses Escape
- **THEN** the picker returns to the icon grid instead of closing the dialog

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

### Requirement: Desktop field definitions

Settings SHALL allow up to 50 fields across six types. (FR-03.6)

#### Scenario: Desktop field definitions in the workspace

- **WHEN** a new choice field is created
- **THEN** its options belong to the definition

### Requirement: Distinguish desktop field usage

The inspector SHALL distinguish unused, empty and filled fields. (FR-03.7)

#### Scenario: Distinguish desktop field usage in the workspace

- **WHEN** a field is applied without a value
- **THEN** it appears as empty

### Requirement: Detach a desktop field

Removal SHALL remove the value only on that album. (FR-03.8)

#### Scenario: Detach a desktop field in the workspace

- **WHEN** the owner reapplies it
- **THEN** the value starts empty

### Requirement: Unique desktop field names

Settings SHALL check names across types. (FR-03.9)

#### Scenario: Unique desktop field names in the workspace

- **WHEN** Rating already exists
- **THEN** rating is refused

### Requirement: Validate desktop field values

Each editor SHALL enforce the domain format. (FR-03.10)

#### Scenario: Validate desktop field values in the workspace

- **WHEN** an invalid calendar date is entered
- **THEN** the editor keeps the input with a reason

### Requirement: Rename a desktop field

Renaming SHALL preserve the definition ID. (FR-03.11)

#### Scenario: Rename a desktop field in the workspace

- **WHEN** a field gets a new name
- **THEN** the existing values remain attached

### Requirement: Guard desktop type changes

Settings SHALL refuse changes to applied definitions. (FR-03.12)

#### Scenario: Guard desktop type changes in the workspace

- **WHEN** only one album in Trash uses the definition
- **THEN** Settings explains why a new field is needed

### Requirement: Explain discarded desktop options

Settings SHALL warn before a type change discards options. (FR-03.13)

#### Scenario: Explain discarded desktop options in the workspace

- **WHEN** a choice changes to text
- **THEN** the editor explains the loss

### Requirement: Unique desktop option labels

The app SHALL enforce uniqueness within one definition. (FR-03.14)

#### Scenario: Unique desktop option labels in the workspace

- **WHEN** two options differ only by case
- **THEN** the duplicate is refused

### Requirement: Add a desktop option

The app SHALL allow up to 100 choices. (FR-03.15)

#### Scenario: Add a desktop option in the workspace

- **WHEN** an option is added
- **THEN** existing selections remain unchanged

### Requirement: Rename a desktop option

The client SHALL keep the option ID. (FR-03.16)

#### Scenario: Rename a desktop option in the workspace

- **WHEN** an option has selections
- **THEN** the new label replaces the old label on those albums

### Requirement: Remove a desktop option

The app SHALL confirm removal of a used option against its current scope. (FR-03.17)

#### Scenario: Remove a desktop option in the workspace

- **WHEN** the impact changes before submission
- **THEN** the owner reviews it again

### Requirement: Delete a desktop field

Deletion SHALL always require confirmation. (FR-03.18)

#### Scenario: Delete a desktop field in the workspace

- **WHEN** an owner selects Delete
- **THEN** the warning includes Trash, shared editing and permanent loss

### Requirement: Restrict desktop fields

Only owners and authorized editors SHALL be offered field values. (FR-03.19)

#### Scenario: Restrict desktop fields in the workspace

- **WHEN** a viewer opens a shared album
- **THEN** no fields or values appear

### Requirement: Manual listening data on desktop

Service links SHALL leave fields unchanged. (FR-03.20)

#### Scenario: Manual listening data on desktop in the workspace

- **WHEN** a person opens a streaming app
- **THEN** Tonaris records no listening event

### Requirement: Navigate the desktop map

The desktop map SHALL follow tree order, keep the camera in history and remember Show lists on this device. (FR-04.5)

#### Scenario: Navigate the desktop map in the workspace

- **WHEN** a focused folder contains only lists
- **THEN** its lists appear without changing the saved setting

### Requirement: Local desktop search

Desktop SHALL search active owned content and include authorized shared results when online. (FR-12.1)

#### Scenario: Local desktop search in the workspace

- **WHEN** a person searches offline
- **THEN** local matches appear with an offline explanation

### Requirement: Desktop quick search

The keyboard shortcut and Search control SHALL open one palette for content and commands. (FR-12.2)

#### Scenario: Desktop quick search in the workspace

- **WHEN** the query starts with >
- **THEN** only commands appear

### Requirement: Shared desktop search

Shared results SHALL use the server scope and only show an accessible path. (FR-12.3)

#### Scenario: Shared desktop search in the workspace

- **WHEN** an earlier request finishes late
- **THEN** the current query keeps its own results

### Requirement: Desktop search scope

Search SHALL match folder and list names, artist credits and album titles. (FR-12.4)

#### Scenario: Desktop search scope in the workspace

- **WHEN** only a description matches
- **THEN** the album stays out of the results

### Requirement: Desktop search ranking

The palette SHALL rank partial matches using the shared folding rules. (FR-12.5)

#### Scenario: Desktop search ranking in the workspace

- **WHEN** a Latin spelling matches a non-Latin name
- **THEN** the result opens its containing view

### Requirement: Desktop search responsiveness

The desktop SHALL show ranked owned previews without waiting for remote results. (FR-12.6)

#### Scenario: Desktop search responsiveness in the workspace

- **WHEN** a group has more than eight matches
- **THEN** Show all expands that group in place

### Requirement: Native save feedback

Desktop SHALL distinguish pending, unconfirmed and failed writes. (FR-09.3)

#### Scenario: Native save feedback in the workspace

- **WHEN** the device goes offline
- **THEN** queued changes remain visible

### Requirement: Review a desktop conflict

Activity SHALL compare original, current and attempted values before resubmission. (FR-09.4)

#### Scenario: Review a desktop conflict in the workspace

- **WHEN** a newer save arrives
- **THEN** the comparison updates before another attempt

### Requirement: Native live changes

Desktop SHALL mark changes received from elsewhere without replacing an open draft. (FR-09.5)

#### Scenario: Native live changes in the workspace

- **WHEN** a remote edit arrives
- **THEN** the active editor retains its text

### Requirement: Desktop collection history

Owners SHALL see 30 days of changes by batch and the organization 24 hours ago. (FR-09.6)

#### Scenario: Desktop collection history in the workspace

- **WHEN** an owner selects changes to undo
- **THEN** they review the targets and see each result

### Requirement: Explain desktop failures

Activity SHALL explain refusals and possible next actions. (FR-13.1)

#### Scenario: Explain desktop failures in the workspace

- **WHEN** a save fails
- **THEN** the person can review the reason

### Requirement: Preserve desktop attempts

Desktop SHALL keep failed inputs on this device until resolved. (FR-13.2)

#### Scenario: Preserve desktop attempts in the workspace

- **WHEN** a person restarts
- **THEN** Activity includes unresolved attempts

### Requirement: Native confirmation

Desktop SHALL distinguish work waiting for confirmation. (FR-13.3)

#### Scenario: Native confirmation in the workspace

- **WHEN** a request has no answer
- **THEN** no success appears

### Requirement: Desktop batch reports

Desktop SHALL keep incomplete reports and close successful batches. (FR-13.4)

#### Scenario: Desktop batch reports in the workspace

- **WHEN** a batch partly fails
- **THEN** the completed changes remain saved

### Requirement: Desktop retries

Desktop SHALL retry eligible failures and their skipped dependents in the same report. (FR-13.5)

#### Scenario: Desktop retries in the workspace

- **WHEN** an answer is uncertain
- **THEN** the app reconciles before retry

### Requirement: Shareable locations

Owners SHALL be able to share a folder or list. (FR-07.1)

#### Scenario: Shareable locations in the workspace

- **WHEN** Collection is open
- **THEN** there is no root sharing action

### Requirement: Explicit sharing

New items SHALL inherit only existing audiences. (FR-07.2)

#### Scenario: Explicit sharing in the workspace

- **WHEN** an owner adds a list
- **THEN** the client creates no grants

### Requirement: Shared owner identity

Recipients SHALL see the owner’s display name. (FR-07.3)

#### Scenario: Shared owner identity in the workspace

- **WHEN** an invitation arrives
- **THEN** the sign-in address stays private

### Requirement: Invitation recipients

Desktop SHALL invite registered accounts. (FR-07.4)

#### Scenario: Invitation recipients in the workspace

- **WHEN** an address is unknown
- **THEN** the owner sees the refusal

### Requirement: Invitation delivery

Owners SHALL see delivery and resend controls. (FR-07.5)

#### Scenario: Invitation delivery in the workspace

- **WHEN** delivery fails
- **THEN** the owner can resend

### Requirement: Answer invitations

Recipients SHALL be able to accept or decline. (FR-07.6)

#### Scenario: Answer invitations in the workspace

- **WHEN** a person declines
- **THEN** other access stays intact

### Requirement: Leave an invitation

Recipients SHALL be able to leave an invitation share. (FR-07.7)

#### Scenario: Leave an invitation in the workspace

- **WHEN** they leave
- **THEN** other routes can remain

### Requirement: Shared descendants

Folders SHALL include current and future descendants. (FR-07.8)

#### Scenario: Shared descendants in the workspace

- **WHEN** the owner creates a child
- **THEN** the sidebar reflects the new scope

### Requirement: Inherited sharing

Owners SHALL see changes in inherited access. (FR-07.9)

#### Scenario: Inherited sharing in the workspace

- **WHEN** a move needs review
- **THEN** the dialog reports sharing impact

### Requirement: Suspended access

Shared content in Trash SHALL stay inaccessible. (FR-07.10)

#### Scenario: Suspended access in the workspace

- **WHEN** an item becomes unavailable
- **THEN** its contents disappear

### Requirement: Shared updates

Desktop SHALL follow the active shared stream. (FR-07.11)

#### Scenario: Shared updates in the workspace

- **WHEN** another person saves
- **THEN** the page refreshes

### Requirement: Private field rules

Viewer pages SHALL hide custom fields. (FR-07.12)

#### Scenario: Private field rules in the workspace

- **WHEN** the owner changes the role to view
- **THEN** the inspector drops those values

### Requirement: Link references

Saving and removing references SHALL be explicit. (FR-07.13)

#### Scenario: Link references in the workspace

- **WHEN** a person removes a reference
- **THEN** grants remain independent

### Requirement: Sharing disclosures

The owner SHALL see scope and field visibility first. (FR-07.14)

#### Scenario: Sharing disclosures in the workspace

- **WHEN** an owner selects Can edit
- **THEN** the dialog explains editing rights and ownership

### Requirement: Grant controls

Owners SHALL be able to inspect, revoke and change invitations. (FR-07.15)

#### Scenario: Grant controls in the workspace

- **WHEN** another path grants access
- **THEN** the dialog explains that it remains

### Requirement: Guest link controls

Guest links SHALL grant view access only. (FR-07.16)

#### Scenario: Guest link controls in the workspace

- **WHEN** the owner disables the link
- **THEN** the old URL stops working

### Requirement: Shared arrangements

Shared presentation SHALL belong to the viewer. (FR-07.17)

#### Scenario: Shared arrangements in the workspace

- **WHEN** a person reorders a list
- **THEN** the order is saved on their own account

### Requirement: Shared roles

The active role SHALL follow effective access. (FR-07.18)

#### Scenario: Shared roles in the workspace

- **WHEN** an editor becomes a viewer
- **THEN** editing tools disappear

### Requirement: Shared content tools

Editors SHALL be able to use the workspace within the share. (FR-07.19)

#### Scenario: Shared content tools in the workspace

- **WHEN** they rename a list
- **THEN** the owner receives that change

### Requirement: Boundaries for editors

Editors SHALL NOT manage grants, definitions or the owner’s Trash. (FR-07.20)

#### Scenario: Boundaries for editors in the workspace

- **WHEN** the shared root is selected
- **THEN** move and delete are unavailable

### Requirement: Shared album changes

Album edits SHALL affect the owner’s record. (FR-07.21)

#### Scenario: Shared album changes in the workspace

- **WHEN** an editor confirms deletion
- **THEN** the result reveals no outside lists and leaves memberships in other shares intact

#### Scenario: Undo a shared list removal

- **WHEN** an editor undoes their last removal after losing sight of the album
- **THEN** the server checks that person's original mutation for the exact entry and current edit permission before restoring it

### Requirement: Copy a shared collection

The destination and copy preview SHALL precede confirmation. (FR-07.22)

#### Scenario: Copy a shared collection in the workspace

- **WHEN** a name is taken
- **THEN** the person chooses a new one

### Requirement: Connected people

Invites SHALL suggest recent eligible people. (FR-07.23)

#### Scenario: Connected people in the workspace

- **WHEN** a person is already invited
- **THEN** the picker skips them

### Requirement: Native People

People SHALL show profiles and grants in both directions. (FR-07.24)

#### Scenario: Native People in the workspace

- **WHEN** a person stops sharing
- **THEN** they confirm outgoing scope including Trash

### Requirement: Owner name guard

Sharing SHALL require a display name. (FR-11.3)

#### Scenario: Owner name guard in the workspace

- **WHEN** the owner has none
- **THEN** the dialog offers to save a name first

### Requirement: Native download

Desktop SHALL offer an export of the owned collection. (FR-08.1)

#### Scenario: Native download in the workspace

- **WHEN** a user chooses Download your data
- **THEN** a native Save dialog opens

### Requirement: Export format

Desktop SHALL save the ZIP from the server. (FR-08.2)

#### Scenario: Export format in the workspace

- **WHEN** a download completes
- **THEN** the archive includes the offline viewer, outline, JSON, schema and README

### Requirement: Export scope

Desktop SHALL explain which saved data is included. (FR-08.3)

#### Scenario: Export scope in the workspace

- **WHEN** someone opens Data
- **THEN** they can see that the export includes Trash

### Requirement: Export exclusions

Desktop SHALL explain exclusions. (FR-08.4)

#### Scenario: Export exclusions in the workspace

- **WHEN** a person considers an export
- **THEN** they know other people’s shared collections stay out

### Requirement: Export consistency

Desktop SHALL stream a single server response. (FR-08.5)

#### Scenario: Export consistency in the workspace

- **WHEN** a download stops early
- **THEN** the previous file stays intact

### Requirement: Export outcomes

Desktop SHALL report progress and errors. (FR-08.6)

#### Scenario: Export outcomes in the workspace

- **WHEN** the hourly limit is reached
- **THEN** the user sees when to try again

### Requirement: Export before deletion

Deletion review SHALL offer export. (FR-08.7)

#### Scenario: Export before deletion in the workspace

- **WHEN** the user reviews deletion
- **THEN** they can download first

### Requirement: Export independence

Desktop SHALL require no provider lookup for a download. (FR-08.8)

#### Scenario: Export independence in the workspace

- **WHEN** an album has no links
- **THEN** it still appears in the export

### Requirement: Connection management

People SHALL be able to inspect and revoke AI connections. (FR-10.3)

#### Scenario: Connection management in the workspace

- **WHEN** a connection is open
- **THEN** its mode and activity are visible

### Requirement: Review a gated operation

Desktop SHALL show scope, client, sharing, recovery and expiry before a decision. (FR-10.6)

#### Scenario: Review a gated operation in the workspace

- **WHEN** an approval expires
- **THEN** the client stops accepting decisions

### Requirement: Review a proposal

Desktop SHALL open private proposals and show individual changes, dependencies and results. (FR-10.10)

#### Scenario: Review a proposal in the workspace

- **WHEN** the owner selects a dependent change alone
- **THEN** application waits for its prerequisite

### Requirement: Profile name guard

The account SHALL retain a display name while sharing. (FR-11.3)

#### Scenario: Profile name guard in the workspace

- **WHEN** the server rejects a blank name
- **THEN** the profile shows why

### Requirement: Verify both addresses

Changing email SHALL require both codes. (FR-11.4)

#### Scenario: Verify both addresses in the workspace

- **WHEN** the first code succeeds
- **THEN** the app asks for the new address’s code

### Requirement: Assisted email recovery

Creators SHALL be able to start and cancel recovery. (FR-11.5)

#### Scenario: Assisted email recovery in the workspace

- **WHEN** a member needs recovery
- **THEN** the creator enters the new address and reason

### Requirement: Desktop admissions

Only creators SHALL see admission controls. (FR-11.6)

#### Scenario: Desktop admissions in the workspace

- **WHEN** a member signs in
- **THEN** creator controls remain hidden

### Requirement: Desktop defaults

Desktop SHALL set list, folder and service preferences. (FR-11.7)

#### Scenario: Desktop defaults in the workspace

- **WHEN** someone changes defaults
- **THEN** remembered views stay intact

### Requirement: Sync desktop preferences

Preferences SHALL use the account save queue. (FR-11.8)

#### Scenario: Sync desktop preferences in the workspace

- **WHEN** the server confirms an edit
- **THEN** another session sees the change

### Requirement: Guest separation

Settings SHALL require an account for remote changes. (FR-11.9)

#### Scenario: Guest separation in the workspace

- **WHEN** the demo is open
- **THEN** no account request is sent

### Requirement: Confirm account deletion

Account deletion SHALL require explicit confirmation of the consequences. (FR-11.10)

#### Scenario: Confirm account deletion in the workspace

- **WHEN** the user cancels
- **THEN** the account stays intact

### Requirement: Deletion status

Desktop SHALL follow confirmed deletion after the session ends. (FR-11.11)

#### Scenario: Deletion status in the workspace

- **WHEN** the job reports failure
- **THEN** the app offers retry

### Requirement: Service preferences

Service settings SHALL control link handling only. (FR-11.12)

#### Scenario: Service preferences in the workspace

- **WHEN** a user chooses app links
- **THEN** they do not authorize a provider

### Requirement: Native settings

Desktop SHALL expose all six Settings sections and account actions, and SHALL open Activity as a compact status popover over the current view with a link to the full report. (FR-11.13, DS-141)

#### Scenario: Native settings in the workspace

- **WHEN** a user adds a passkey
- **THEN** the browser opens account settings

#### Scenario: Open Activity popover without leaving the collection

- **WHEN** a user selects Activity or the toolbar sync status
- **THEN** a summary popover opens over the current view and offers View full report when work needs attention

### Requirement: Account legal links

The account menu SHALL link to Terms and Privacy. (FR-11.14)

#### Scenario: Account legal links in the workspace

- **WHEN** a user chooses Privacy
- **THEN** the public page opens

### Requirement: Feedback link

Desktop SHALL provide a route to feedback. (FR-11.15)

#### Scenario: Feedback link in the workspace

- **WHEN** the server advertises its feedback link and a user follows it
- **THEN** the board opens in their browser through Tonaris sign-in

### Requirement: Profile details

Members SHALL be able to edit avatar color, About and up to four favorite albums. (FR-11.16)

#### Scenario: Profile details in the workspace

- **WHEN** a favorite is in Trash
- **THEN** it stays hidden from other members

### Requirement: Desktop sidebar row commands

The desktop sidebar SHALL expose folder and list commands from the row menu, right-click and Shift+F10 acting on the invoked row without changing the open location, and SHALL support 700 ms multi-character tree type-ahead. (FR-01.3, DS-27)

#### Scenario: Create from a sidebar row menu

- **WHEN** the owner chooses New folder from a list's row menu while another location is open
- **THEN** the dialog targets the list's parent folder and leaves the open location unchanged

#### Scenario: Quick color and icon from a row menu

- **WHEN** the owner picks a color from the row Color flyout or chooses an icon from the row Icon picker
- **THEN** the change applies immediately to that row without navigating away

### Requirement: Desktop owner sharing indicators

The desktop owner tree and collection SHALL show direct and inherited people and link sharing indicators resolved against the owner tree. (FR-07.1, DS-133)

#### Scenario: Inherited sharing badge on a nested folder

- **WHEN** a parent folder is shared with people and a child folder is shared by link
- **THEN** a descendant shows both people and link indicators marked as inherited through a folder above

### Requirement: Desktop streaming-service reordering

Desktop Preferences SHALL allow reordering streaming services by dragging rows or pressing Option/Alt with Up or Down. (FR-06.6)

#### Scenario: Reorder services by keyboard

- **WHEN** a user presses Option+Down or Alt+Down on a streaming service row in Preferences
- **THEN** the client saves the updated service order

### Requirement: Desktop pointer transitions

Desktop pointer interactions SHALL use short transitions that continue from their current position on reversal, remain immediate for keyboard navigation and right-click menus, and disable motion when Reduce Motion is enabled. (FR-01.3, DS-131)

#### Scenario: Interrupt an active transition with Reduce Motion

- **WHEN** Reduce Motion turns on while the inspector or sidebar is transitioning
- **THEN** the control snaps to its final state and stops requesting animation frames
