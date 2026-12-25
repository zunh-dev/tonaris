## ADDED Requirements

### Requirement: Offline viewer
The export SHALL include a self-contained collection viewer that works offline (FR-08.2).

#### Scenario: Browse a download
- **WHEN** an owner opens the extracted viewer without a connection
- **THEN** they can browse folders and lists, search albums and inspect metadata without signing in

#### Scenario: Handle untrusted text
- **WHEN** a record contains markup or a remote address
- **THEN** the viewer displays it as text without executing it or fetching resources

## MODIFIED Requirements

### Requirement: The export holds every album once
The export builder SHALL produce `tonaris-export.json` version 1.5 with its creation time (FR-08.3, FR-08.5, TS-81). It SHALL include every album the owner saved, active, in Unsorted or in Trash, exactly once, with its metadata, service links, identifiers, provenance and custom-field values.

#### Scenario: An album in two lists
- **WHEN** an album is in two lists and an owner exports
- **THEN** the album appears once in `albums`, and both lists' `albumIds` reference it

### Requirement: The owner downloads the archive from the app
`GET /v1/export` SHALL answer the signed-in owner with a ZIP of `tonaris-export.json`, `tonaris-export.schema.json`, `collection.md`, `collection.html` and `README.md`, named `tonaris-export-YYYYMMDD-HHmm.zip`, built from one read-only snapshot (FR-08.1, TS-80). It SHALL require a session, and exporting SHALL change no data.

#### Scenario: A download
- **WHEN** a signed-in owner asks for an export
- **THEN** they get a dated ZIP of the five files, and their collection is unchanged

#### Scenario: No session
- **WHEN** a request without a session asks for an export
- **THEN** it is refused with `401`
