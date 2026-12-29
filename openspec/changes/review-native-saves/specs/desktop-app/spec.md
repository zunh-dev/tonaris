## ADDED Requirements

### Requirement: Native save feedback

Desktop SHALL distinguish pending, unconfirmed and failed writes. (FR-09.3)

#### Scenario: Native save feedback in the workspace

- **WHEN** the device goes offline
- **THEN** queued changes remain visible

### Requirement: Review a desktop conflict

Activity SHALL compare original, current and attempted values before resubmission. (FR-09.4)

#### Scenario: Review a desktop conflict in the workspace

- **WHEN** a newer save arrives
- **THEN** the comparison updates before another attempt

### Requirement: Native live changes

Desktop SHALL mark changes received from elsewhere without replacing an open draft. (FR-09.5)

#### Scenario: Native live changes in the workspace

- **WHEN** a remote edit arrives
- **THEN** the active editor retains its text

### Requirement: Desktop collection history

Owners SHALL see 30 days of changes by batch and the organization 24 hours ago. (FR-09.6)

#### Scenario: Desktop collection history in the workspace

- **WHEN** an owner selects changes to undo
- **THEN** they review the targets and see each result

### Requirement: Explain desktop failures

Activity SHALL explain refusals and possible next actions. (FR-13.1)

#### Scenario: Explain desktop failures in the workspace

- **WHEN** a save fails
- **THEN** the person can review the reason

### Requirement: Preserve desktop attempts

Desktop SHALL keep failed inputs on this device until resolved. (FR-13.2)

#### Scenario: Preserve desktop attempts in the workspace

- **WHEN** a person restarts
- **THEN** Activity includes unresolved attempts

### Requirement: Native confirmation

Desktop SHALL distinguish work waiting for confirmation. (FR-13.3)

#### Scenario: Native confirmation in the workspace

- **WHEN** a request has no answer
- **THEN** no success appears

### Requirement: Desktop batch reports

Desktop SHALL keep incomplete reports and close successful batches. (FR-13.4)

#### Scenario: Desktop batch reports in the workspace

- **WHEN** a batch partly fails
- **THEN** the completed changes remain saved

### Requirement: Desktop retries

Desktop SHALL retry eligible failures and their skipped dependents in the same report. (FR-13.5)

#### Scenario: Desktop retries in the workspace

- **WHEN** an answer is uncertain
- **THEN** the app reconciles before retry
