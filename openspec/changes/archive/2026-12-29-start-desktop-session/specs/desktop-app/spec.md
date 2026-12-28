# Spec Delta

## ADDED Requirements

### Requirement: Desktop session lifetime
The desktop client SHALL keep credentials in the operating system's credential store, resume a valid account and clear local account data on sign-out (FR-11.1).

#### Scenario: Another request already refreshed the credentials
- **WHEN** two requests need a new access token together
- **THEN** the app exchanges the refresh token once and both use the same new credentials

#### Scenario: An edit is waiting to send
- **WHEN** the person chooses Sign out
- **THEN** they can keep working or confirm discarding outstanding changes before the account is cleared

#### Scenario: A required update
- **WHEN** the server requires a version newer than the running app
- **THEN** the app shows the required version and a download action before opening the collection

#### Scenario: Explore a demo
- **WHEN** the person launches with `--demo`
- **THEN** they can browse, search and edit the example collection without a network request or access to saved credentials or collections

### Requirement: Desktop agreement
The desktop client SHALL offer Terms and Privacy from welcome and require agreement to the current version before starting sync (FR-11.14).

#### Scenario: New terms
- **WHEN** the account has yet to accept the current version
- **THEN** the person can read the terms, agree and continue or sign out without opening the collection
