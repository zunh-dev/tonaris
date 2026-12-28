# Proposal

## Why

#722 lets the desktop app sign in through the existing web page and use the same account on the API. Today the API refuses every bearer token on `/v1`.

## What Changes

- Register the desktop app as a public client with a loopback callback, proof key and rotating refresh tokens (FR-11.1).
- Check account grants on authenticated requests and streams. Keep AI connections separate (FR-11.13).
- Let the desktop app check the minimum version before signing in.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `accounts` accepts a live desktop grant for the signed-in person.
- `desktop-app` checks the minimum version at startup.
- `mcp-access` keeps AI grants separate from native sign-ins.

## Impact

The API, OAuth client registration, revocation ledger, sync streams and OpenAPI change. Web sign-in and the Help pages and pictures stay the same (FR-16).
