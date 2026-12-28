# Spec Delta

## ADDED Requirements

### Requirement: Desktop sign-in
The API SHALL accept the registered desktop public client through browser sign-in with S256 PKCE, an IPv4 or IPv6 loopback callback and a separate grant per sign-in (FR-11.1, TS-30). It SHALL check the API audience, token expiry and live grant without reading any accompanying cookie.

#### Scenario: Browser handoff
- **WHEN** a signed-in person authorizes the desktop app on a fresh loopback port
- **THEN** the browser returns a code without a consent page and only the matching verifier can exchange it

#### Scenario: Conflicting credentials
- **WHEN** a desktop token accompanies another person's cookie on a sync request
- **THEN** the request acts only for the token's account and a bad token gets 401

#### Scenario: Revoked sign-in
- **WHEN** a desktop sign-in ends through revocation, refresh token reuse, recovery or account deletion
- **THEN** its change streams end and its tokens no longer open the collection
