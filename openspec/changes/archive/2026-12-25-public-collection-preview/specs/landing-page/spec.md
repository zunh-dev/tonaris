## MODIFIED Requirements

### Requirement: The landing page says what Tonaris is

Visitors SHALL see how to collect albums across services and how to join by invitation. They SHALL be able to reach examples and features on the same page, and open Help and sign-in (FR-16.6).

#### Scenario: Following an album

- **WHEN** someone opens How it works
- **THEN** the same album appears through capture, filing and service choice

#### Scenario: Reading the page
- **WHEN** a visitor opens `/welcome`
- **THEN** they can open How it works and Features, and Sign in leads to `/sign-in`

#### Scenario: On a phone
- **WHEN** a visitor opens `/welcome` on a phone
- **THEN** the page fits the screen's width, and axe finds nothing at either width

### Requirement: The landing page shows the app with invented albums

The welcome page SHALL render a populated read-only collection of fictional albums, with original artwork, folders and lists. Its demo SHALL be independent of account data and SHALL make no collection writes (FR-16.6).

#### Scenario: No invitation

- **WHEN** a visitor chooses a list and opens an album
- **THEN** the chosen album opens and the visitor can browse the sample lists

#### Scenario: The workspace picture
- **WHEN** a screen reader reaches the sample list
- **THEN** it hears named buttons and the selected album

### Requirement: The landing page's pictures keep up with the app's look

The demo SHALL show the current Grid, Rows and Gatefold layouts with responsive controls (DS-120).

#### Scenario: Changing layout

- **WHEN** a visitor switches from Gatefold to Grid and opens an album
- **THEN** the details open without changing the layout

#### Scenario: The workspace picture shows a grid
- **WHEN** a visitor looks at the demo grid on a desktop
- **THEN** it shows multiple rows of albums with artwork and metadata

#### Scenario: On a phone
- **WHEN** a visitor opens the landing page 390 px wide
- **THEN** the pictures fit the screen, with no sideways scrolling
