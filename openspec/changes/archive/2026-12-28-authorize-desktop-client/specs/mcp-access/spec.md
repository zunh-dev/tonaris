# Spec Delta

## MODIFIED Requirements

### Requirement: Connection management stays in the app
Listing and revoking AI connections SHALL be app-only (X-03, FR-11.13). `/v1/connections` SHALL accept a web session or a native API grant and omit native grants. No MCP tool SHALL manage connections. MCP tokens SHALL be refused on `/v1` and native tokens SHALL be refused on `/mcp` (TS-62).

#### Scenario: An MCP token on /v1
- **WHEN** a client sends its MCP access token to `/v1/connections`
- **THEN** it gets `401`, and nothing is listed

#### Scenario: A desktop grant
- **WHEN** a person lists AI connections with the desktop app
- **THEN** the list excludes their desktop sign-ins and the desktop token cannot call MCP
