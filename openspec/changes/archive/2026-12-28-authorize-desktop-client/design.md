# Design

## Context

Better Auth already drives the browser, PKCE and token exchange. Tonaris verifies MCP access tokens with local keys and checks a consent before each call. A desktop sign-in skips consent and must remain distinct from AI clients and from another desktop on the same account.

## Goals / Non-Goals

Give desktop the account principal used by the browser. Keep native sign-ins out of AI connections. Mobile clients, the app list and native key storage follow separately.

## Decisions

- Register a public client at startup. Restrict its redirect to the two literal loopback addresses and the callback path. Require a port, S256 and the API resource.
- Give each authorization a new reference. Better Auth carries it on rotated refresh rows and signs it into the access token. A live row identifies the grant, so signing in again cannot revive an earlier access token. Reuse those rows instead of creating a second grant store.
- Check the signed client, scope, issuer, audience and expiry, then load the current user from the live grant. Use that grant to close both owner and shared streams. Record native revocations in the existing ID-only ledger.

## Risks / Trade-offs

- The MCP provider tolerates a retried refresh for a short time. Serialize desktop exchanges and reject reuse immediately without changing the MCP policy.
- Recovery can leave AI connections active. End native grants independently of that choice.
- An absent minimum version keeps older clients usable during rollout. Expose the configured value through an additive public route.
