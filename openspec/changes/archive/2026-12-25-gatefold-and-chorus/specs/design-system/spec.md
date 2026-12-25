## MODIFIED Requirements

### Requirement: The logo identifies Tonaris

Tonaris SHALL use the five tilted shapes of Chorus for its wordmark, favicon and installed icons (DS-19).

#### Scenario: Opening the site

- **WHEN** someone opens Tonaris
- **THEN** the public wordmark and workspace use the same symbol as the installed app

#### Scenario: A browser tab
- **WHEN** a page of Tonaris opens in a browser
- **THEN** its tab shows the mark, from the web app's own `favicon.svg`

#### Scenario: The sidebar
- **WHEN** an owner opens the workspace on the desktop
- **THEN** the sidebar's header shows the mark beside "Tonaris"

### Requirement: Typography

Controls and body text SHALL use self-hosted Inter with system fallbacks. List names, album titles in Gatefold and public display headings SHALL use a serif stack (DS-13).

#### Scenario: Opening an album list

- **WHEN** the person reads the list name and uses its toolbar
- **THEN** the title uses display type while controls use Inter

#### Scenario: Inter loads from Tonaris
- **WHEN** a page loads
- **THEN** Inter Variable is requested from the web app's own origin, and no request goes to a font CDN

#### Scenario: Unsupported scripts fall back
- **WHEN** saved text contains characters Inter does not cover, such as CJK
- **THEN** they render in a system font from the fallback stack instead of as missing glyphs

#### Scenario: Larger on a phone
- **WHEN** the workspace is narrower than 768 px
- **THEN** rows and menus use 15px text, and the desktop keeps 13px

### Requirement: The neutrals lean toward the accent

The dark theme SHALL use near-neutral graphite and pale controls with restrained artwork accents (Q-02, DS-12). The album panel in a list SHALL use the list palette.

#### Scenario: Two covers with different colors

- **WHEN** another album opens in the same list
- **THEN** controls stay legible and the inspector keeps the list hue

#### Scenario: The page background
- **WHEN** any page of the web app loads
- **THEN** its background is `bg.app`, the graphite background token

#### Scenario: Contrast still holds
- **WHEN** the contrast test computes the new text and boundary tokens against the four surfaces
- **THEN** every ratio meets its DS-14 minimum
