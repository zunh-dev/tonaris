## ADDED Requirements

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
