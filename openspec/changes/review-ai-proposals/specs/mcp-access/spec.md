## ADDED Requirements

### Requirement: Review an agent's proposed edits
Tonaris SHALL let a Manage collection agent propose edits for the signed-in owner to decide once (FR-10.10).

#### Scenario: Choose edits
- **WHEN** an agent proposes edits and the owner selects some with their prerequisites
- **THEN** only selected edits run under that connection and each shows its outcome

#### Scenario: Discard or lose access
- **WHEN** the owner discards a proposal, the connection is revoked or the link expires
- **THEN** the proposal cannot change the collection

#### Scenario: Protect other actions
- **WHEN** a client asks to include an app-only or gated action
- **THEN** Tonaris refuses the proposal and makes no changes
