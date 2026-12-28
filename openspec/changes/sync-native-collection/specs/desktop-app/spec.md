# Spec Delta

## ADDED Requirements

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
