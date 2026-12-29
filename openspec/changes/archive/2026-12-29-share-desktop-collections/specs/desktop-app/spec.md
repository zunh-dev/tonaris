## ADDED Requirements

### Requirement: Shareable locations

Owners SHALL be able to share a folder or list. (FR-07.1)

#### Scenario: Shareable locations in the workspace

- **WHEN** Collection is open
- **THEN** there is no root sharing action

### Requirement: Explicit sharing

New items SHALL inherit only existing audiences. (FR-07.2)

#### Scenario: Explicit sharing in the workspace

- **WHEN** an owner adds a list
- **THEN** the client creates no grants

### Requirement: Shared owner identity

Recipients SHALL see the owner’s display name. (FR-07.3)

#### Scenario: Shared owner identity in the workspace

- **WHEN** an invitation arrives
- **THEN** the sign-in address stays private

### Requirement: Invitation recipients

Desktop SHALL invite registered accounts. (FR-07.4)

#### Scenario: Invitation recipients in the workspace

- **WHEN** an address is unknown
- **THEN** the owner sees the refusal

### Requirement: Invitation delivery

Owners SHALL see delivery and resend controls. (FR-07.5)

#### Scenario: Invitation delivery in the workspace

- **WHEN** delivery fails
- **THEN** the owner can resend

### Requirement: Answer invitations

Recipients SHALL be able to accept or decline. (FR-07.6)

#### Scenario: Answer invitations in the workspace

- **WHEN** a person declines
- **THEN** other access stays intact

### Requirement: Leave an invitation

Recipients SHALL be able to leave an invitation share. (FR-07.7)

#### Scenario: Leave an invitation in the workspace

- **WHEN** they leave
- **THEN** other routes can remain

### Requirement: Shared descendants

Folders SHALL include current and future descendants. (FR-07.8)

#### Scenario: Shared descendants in the workspace

- **WHEN** the owner creates a child
- **THEN** the sidebar reflects the new scope

### Requirement: Inherited sharing

Owners SHALL see changes in inherited access. (FR-07.9)

#### Scenario: Inherited sharing in the workspace

- **WHEN** a move needs review
- **THEN** the dialog reports sharing impact

### Requirement: Suspended access

Shared content in Trash SHALL stay inaccessible. (FR-07.10)

#### Scenario: Suspended access in the workspace

- **WHEN** an item becomes unavailable
- **THEN** its contents disappear

### Requirement: Shared updates

Desktop SHALL follow the active shared stream. (FR-07.11)

#### Scenario: Shared updates in the workspace

- **WHEN** another person saves
- **THEN** the page refreshes

### Requirement: Private field rules

Viewer pages SHALL hide custom fields. (FR-07.12)

#### Scenario: Private field rules in the workspace

- **WHEN** the owner changes the role to view
- **THEN** the inspector drops those values

### Requirement: Link references

Saving and removing references SHALL be explicit. (FR-07.13)

#### Scenario: Link references in the workspace

- **WHEN** a person removes a reference
- **THEN** grants remain independent

### Requirement: Sharing disclosures

The owner SHALL see scope and field visibility first. (FR-07.14)

#### Scenario: Sharing disclosures in the workspace

- **WHEN** an owner selects Can edit
- **THEN** the dialog explains editing rights and ownership

### Requirement: Grant controls

Owners SHALL be able to inspect, revoke and change invitations. (FR-07.15)

#### Scenario: Grant controls in the workspace

- **WHEN** another path grants access
- **THEN** the dialog explains that it remains

### Requirement: Guest link controls

Guest links SHALL grant view access only. (FR-07.16)

#### Scenario: Guest link controls in the workspace

- **WHEN** the owner disables the link
- **THEN** the old URL stops working

### Requirement: Shared arrangements

Shared presentation SHALL belong to the viewer. (FR-07.17)

#### Scenario: Shared arrangements in the workspace

- **WHEN** a person reorders a list
- **THEN** the order is saved on their own account

### Requirement: Shared roles

The active role SHALL follow effective access. (FR-07.18)

#### Scenario: Shared roles in the workspace

- **WHEN** an editor becomes a viewer
- **THEN** editing tools disappear

### Requirement: Shared content tools

Editors SHALL be able to use the workspace within the share. (FR-07.19)

#### Scenario: Shared content tools in the workspace

- **WHEN** they rename a list
- **THEN** the owner receives that change

### Requirement: Boundaries for editors

Editors SHALL NOT manage grants, definitions or the owner’s Trash. (FR-07.20)

#### Scenario: Boundaries for editors in the workspace

- **WHEN** the shared root is selected
- **THEN** move and delete are unavailable

### Requirement: Shared album changes

Album edits SHALL affect the owner’s record. (FR-07.21)

#### Scenario: Shared album changes in the workspace

- **WHEN** an editor confirms deletion
- **THEN** the result reveals no outside lists and leaves memberships in other shares intact

#### Scenario: Undo a shared list removal

- **WHEN** an editor undoes their last removal after losing sight of the album
- **THEN** the server checks that person's original mutation for the exact entry and current edit permission before restoring it

### Requirement: Copy a shared collection

The destination and copy preview SHALL precede confirmation. (FR-07.22)

#### Scenario: Copy a shared collection in the workspace

- **WHEN** a name is taken
- **THEN** the person chooses a new one

### Requirement: Connected people

Invites SHALL suggest recent eligible people. (FR-07.23)

#### Scenario: Connected people in the workspace

- **WHEN** a person is already invited
- **THEN** the picker skips them

### Requirement: Native People

People SHALL show profiles and grants in both directions. (FR-07.24)

#### Scenario: Native People in the workspace

- **WHEN** a person stops sharing
- **THEN** they confirm outgoing scope including Trash

### Requirement: Owner name guard

Sharing SHALL require a display name. (FR-11.3)

#### Scenario: Owner name guard in the workspace

- **WHEN** the owner has none
- **THEN** the dialog offers to save a name first
