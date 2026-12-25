## MODIFIED Requirements

### Requirement: Settings has its own navigation
Settings pages SHALL share a subnav listing the settings pages that exist, in DS-92's order, with the current page marked (DS-92). The Settings link above Activity in the desktop sidebar and the account menu's Settings item SHALL open Settings → Preferences.

#### Scenario: From Preferences to Connections
- **WHEN** an owner opens Settings from the account menu, then Connections in the subnav
- **THEN** Settings → Preferences opens first, then Settings → Connections, marked as the current page

#### Scenario: Opening Settings directly
- **WHEN** a person chooses Settings above Activity on desktop
- **THEN** Preferences opens and the sidebar marks Settings while any settings page is open
