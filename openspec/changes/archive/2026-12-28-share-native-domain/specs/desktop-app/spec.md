# Spec Delta

## ADDED Requirements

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
