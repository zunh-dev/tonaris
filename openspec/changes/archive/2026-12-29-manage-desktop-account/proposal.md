## Why

#735 lets desktop users manage their preferences, access and account without leaving the collection. People need to see the exact changes requested by an AI client before deciding.

## What Changes

Implement FR-08.1 through FR-08.8, FR-10.3, FR-10.6, FR-10.10 and FR-11.3 through FR-11.16. Use the existing account routes and the platform Save dialog. Return an optional public feedback link in the desktop startup response. Hand off passkey registration to web Settings.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-app` adds the workflow in #735.

## Impact

Desktop, the API, OpenAPI, Rust contract bindings and the disposable browser test change. No web Help pages or pictures change.
