## ADDED Requirements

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
