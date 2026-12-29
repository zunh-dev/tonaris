## ADDED Requirements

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
