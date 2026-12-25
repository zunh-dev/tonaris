## ADDED Requirements

### Requirement: Owners can inspect and undo recent changes

Tonaris SHALL show the owner 30 days of collection changes by batch and the organization 24 hours ago and allow selective undo of safe edits under current permissions (FR-09.6).

#### Scenario: Undo part of a batch

- **WHEN** an owner chooses two changes and one target has since changed
- **THEN** the independent change is reversed, the later edit stays and both outcomes are shown

#### Scenario: Inspect yesterday

- **WHEN** the owner asks how the collection looked 24 hours ago
- **THEN** the earlier folder and list paths and counts appear with any gaps identified

#### Scenario: Respect access and deletion

- **WHEN** the target is gone, outside the owner's collection or undo could change sharing
- **THEN** Tonaris refuses that change and preserves access and deletion rules
