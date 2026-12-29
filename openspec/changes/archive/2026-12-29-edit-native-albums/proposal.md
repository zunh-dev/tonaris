# Edit albums in the native inspector

## Why

People need to inspect and correct albums without losing their place in a list. Issue #728 covers FR-02.6, FR-02.8, FR-03.1 to FR-03.5, FR-04.1 to FR-04.4 and FR-06.1 to FR-06.6.

## What Changes

- Keep the List and Album panels in one resizable column and jump to a decade or an album missing details.
- Edit the record, links, artwork, Markdown description and list memberships.
- Open the chosen service in the configured app or browser.

## Capabilities

### Modified Capabilities

- `desktop-app` gains list statistics, record editors, cover selection and service launchers.

## Impact

The desktop client uses existing commands and signed images. No API or schema changes. No web Help pages or pictures change.
