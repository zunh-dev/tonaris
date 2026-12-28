# Spec Delta

## ADDED Requirements

### Requirement: Minimum desktop version
Before sign-in the desktop app SHALL be able to read the minimum supported version from the API (FR-11.1, TS-09).

#### Scenario: No minimum
- **WHEN** the server has no minimum desktop version
- **THEN** the public version check returns a null minimum

#### Scenario: Required update
- **WHEN** the operator sets a minimum desktop version
- **THEN** the public version check returns that version
