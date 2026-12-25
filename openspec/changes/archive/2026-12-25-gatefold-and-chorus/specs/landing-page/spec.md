## MODIFIED Requirements

### Requirement: The landing page says what Tonaris is

Visitors SHALL see how to collect albums across services and how to join by invitation. They SHALL be able to open a four-step tour, feature examples, Help and sign-in (FR-16.6).

#### Scenario: Following an album

- **WHEN** someone opens How it works
- **THEN** the same album appears through capture, filing, notes and service choice

#### Scenario: Reading the page
- **WHEN** a visitor opens `/welcome`
- **THEN** they can open How it works and Features, and Sign in leads to `/sign-in`

#### Scenario: On a phone
- **WHEN** a visitor opens `/welcome` on a phone
- **THEN** the page fits the screen's width, and axe finds nothing at either width

### Requirement: The landing page shows the app with invented albums

The welcome page SHALL render with original artwork for fictional albums and a selector. Its demo SHALL be independent of account data and SHALL make no collection writes (FR-16.6).

#### Scenario: No invitation

- **WHEN** a visitor changes the featured album and explores the demo
- **THEN** the chosen album opens and the visitor can browse the sample lists

#### Scenario: The workspace picture
- **WHEN** a screen reader reaches the sample list
- **THEN** it hears named buttons and the selected album

### Requirement: The landing page's pictures keep up with the app's look

The demo SHALL show the current Grid, Rows and Gatefold layouts with responsive controls (DS-120).

#### Scenario: Changing layout

- **WHEN** a visitor switches from Gatefold to Grid and opens an album
- **THEN** the demo shows the chosen album in Gatefold

#### Scenario: The workspace picture shows a grid
- **WHEN** a visitor looks at the demo grid on a desktop
- **THEN** it shows the ten invented albums in Late night with artwork and metadata

#### Scenario: On a phone
- **WHEN** a visitor opens the landing page 390 px wide
- **THEN** the pictures fit the screen, with no sideways scrolling

### Requirement: A signed-in visitor to the landing page is offered the app

The server SHALL render Sign in for everyone. After a successful session check the browser SHALL offer Open Tonaris instead (DS-120).

#### Scenario: Signed in

- **WHEN** a signed-in visitor opens the landing page
- **THEN** Open Tonaris leads to the workspace and the sample stays fictional

#### Scenario: Opening the app
- **WHEN** they choose Open Tonaris
- **THEN** their collection opens

#### Scenario: The server's page
- **WHEN** the server renders `/welcome` for a request with a session
- **THEN** the page offers Sign in, as for everyone
