## ADDED Requirements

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
