# Tasks

## 1. Browser sign-in and API access

- [x] 1.1 Register the public desktop client and restrict authorization. Exercise both loopback addresses, invalid callbacks and PKCE in API tests.
- [x] 1.2 Verify the API token and current account. Test audience isolation, conflicting cookies, creator access and the AI connection list.
- [x] 1.3 Run sync conformance with both cookies and desktop bearer credentials, including reconnects.

## 2. Grant lifetime and startup

- [x] 2.1 Enforce refresh rotation and immediate revocation. Test reuse, sign-out, open streams, ledger events, recovery and account deletion.
- [x] 2.2 Publish the version route and document the grant and startup contracts. Test null and configured versions and verify regenerated OpenAPI.
