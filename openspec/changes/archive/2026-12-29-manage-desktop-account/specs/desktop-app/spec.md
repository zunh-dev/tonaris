## ADDED Requirements

### Requirement: Native download

Desktop SHALL offer an export of the owned collection. (FR-08.1)

#### Scenario: Native download in the workspace

- **WHEN** a user chooses Download your data
- **THEN** a native Save dialog opens

### Requirement: Export format

Desktop SHALL save the ZIP from the server. (FR-08.2)

#### Scenario: Export format in the workspace

- **WHEN** a download completes
- **THEN** the archive includes the offline viewer, outline, JSON, schema and README

### Requirement: Export scope

Desktop SHALL explain which saved data is included. (FR-08.3)

#### Scenario: Export scope in the workspace

- **WHEN** someone opens Data
- **THEN** they can see that the export includes Trash

### Requirement: Export exclusions

Desktop SHALL explain exclusions. (FR-08.4)

#### Scenario: Export exclusions in the workspace

- **WHEN** a person considers an export
- **THEN** they know other people’s shared collections stay out

### Requirement: Export consistency

Desktop SHALL stream a single server response. (FR-08.5)

#### Scenario: Export consistency in the workspace

- **WHEN** a download stops early
- **THEN** the previous file stays intact

### Requirement: Export outcomes

Desktop SHALL report progress and errors. (FR-08.6)

#### Scenario: Export outcomes in the workspace

- **WHEN** the hourly limit is reached
- **THEN** the user sees when to try again

### Requirement: Export before deletion

Deletion review SHALL offer export. (FR-08.7)

#### Scenario: Export before deletion in the workspace

- **WHEN** the user reviews deletion
- **THEN** they can download first

### Requirement: Export independence

Desktop SHALL require no provider lookup for a download. (FR-08.8)

#### Scenario: Export independence in the workspace

- **WHEN** an album has no links
- **THEN** it still appears in the export

### Requirement: Connection management

People SHALL be able to inspect and revoke AI connections. (FR-10.3)

#### Scenario: Connection management in the workspace

- **WHEN** a connection is open
- **THEN** its mode and activity are visible

### Requirement: Review a gated operation

Desktop SHALL show scope, client, sharing, recovery and expiry before a decision. (FR-10.6)

#### Scenario: Review a gated operation in the workspace

- **WHEN** an approval expires
- **THEN** the client stops accepting decisions

### Requirement: Review a proposal

Desktop SHALL open private proposals and show individual changes, dependencies and results. (FR-10.10)

#### Scenario: Review a proposal in the workspace

- **WHEN** the owner selects a dependent change alone
- **THEN** application waits for its prerequisite

### Requirement: Profile name guard

The account SHALL retain a display name while sharing. (FR-11.3)

#### Scenario: Profile name guard in the workspace

- **WHEN** the server rejects a blank name
- **THEN** the profile shows why

### Requirement: Verify both addresses

Changing email SHALL require both codes. (FR-11.4)

#### Scenario: Verify both addresses in the workspace

- **WHEN** the first code succeeds
- **THEN** the app asks for the new address’s code

### Requirement: Assisted email recovery

Creators SHALL be able to start and cancel recovery. (FR-11.5)

#### Scenario: Assisted email recovery in the workspace

- **WHEN** a member needs recovery
- **THEN** the creator enters the new address and reason

### Requirement: Desktop admissions

Only creators SHALL see admission controls. (FR-11.6)

#### Scenario: Desktop admissions in the workspace

- **WHEN** a member signs in
- **THEN** creator controls remain hidden

### Requirement: Desktop defaults

Desktop SHALL set list, folder and service preferences. (FR-11.7)

#### Scenario: Desktop defaults in the workspace

- **WHEN** someone changes defaults
- **THEN** remembered views stay intact

### Requirement: Sync desktop preferences

Preferences SHALL use the account save queue. (FR-11.8)

#### Scenario: Sync desktop preferences in the workspace

- **WHEN** the server confirms an edit
- **THEN** another session sees the change

### Requirement: Guest separation

Settings SHALL require an account for remote changes. (FR-11.9)

#### Scenario: Guest separation in the workspace

- **WHEN** the demo is open
- **THEN** no account request is sent

### Requirement: Confirm account deletion

Account deletion SHALL require explicit confirmation of the consequences. (FR-11.10)

#### Scenario: Confirm account deletion in the workspace

- **WHEN** the user cancels
- **THEN** the account stays intact

### Requirement: Deletion status

Desktop SHALL follow confirmed deletion after the session ends. (FR-11.11)

#### Scenario: Deletion status in the workspace

- **WHEN** the job reports failure
- **THEN** the app offers retry

### Requirement: Service preferences

Service settings SHALL control link handling only. (FR-11.12)

#### Scenario: Service preferences in the workspace

- **WHEN** a user chooses app links
- **THEN** they do not authorize a provider

### Requirement: Native settings

Desktop SHALL expose all six sections and account actions. (FR-11.13)

#### Scenario: Native settings in the workspace

- **WHEN** a user adds a passkey
- **THEN** the browser opens account settings

### Requirement: Account legal links

The account menu SHALL link to Terms and Privacy. (FR-11.14)

#### Scenario: Account legal links in the workspace

- **WHEN** a user chooses Privacy
- **THEN** the public page opens

### Requirement: Feedback link

Desktop SHALL provide a route to feedback. (FR-11.15)

#### Scenario: Feedback link in the workspace

- **WHEN** the server advertises its feedback link and a user follows it
- **THEN** the board opens in their browser through Tonaris sign-in

### Requirement: Profile details

Members SHALL be able to edit avatar color, About and up to four favorite albums. (FR-11.16)

#### Scenario: Profile details in the workspace

- **WHEN** a favorite is in Trash
- **THEN** it stays hidden from other members
