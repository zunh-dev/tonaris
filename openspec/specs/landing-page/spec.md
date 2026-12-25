# landing-page Specification

## Purpose
The public landing page at `/welcome`: where a signed-out visit to `/` arrives, what it says about Tonaris, its pictures of the app with invented albums, and the wordmarks that lead to it (DS-120, DS-32; TON-155).

## Requirements

### Requirement: Signed-out visitors to the root path see the landing page
A visit to `/` without a session SHALL lead to the landing page, `/welcome` (DS-32, DS-120): the web server SHALL answer a request without a session cookie with a redirect there, and the browser SHALL send a signed-out `/` there too. A signed-in visit SHALL still open the last view.

#### Scenario: A first visit
- **WHEN** someone with no session opens `/`
- **THEN** they arrive at `/welcome`, and the response for it already contains the page's heading

#### Scenario: Signed in
- **WHEN** a signed-in person opens `/`
- **THEN** they land on their last collection view, or `/c`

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

The welcome page SHALL render a populated read-only collection of fictional albums, with original artwork, folders and lists. Its demo SHALL be independent of account data and SHALL make no collection writes (FR-16.6). Visitors SHALL be able to browse Rock, Metal, Jazz and Electronic lists. Large album illustrations SHALL use artwork sized for high-density screens.

#### Scenario: No invitation

- **WHEN** a visitor chooses a list and opens an album
- **THEN** the chosen album opens and the visitor can browse the sample lists

#### Scenario: The workspace picture
- **WHEN** a screen reader reaches the sample list
- **THEN** it hears named buttons and the selected album

#### Scenario: Browsing by genre

- **WHEN** a visitor chooses Rock, Metal, Jazz or Electronic
- **THEN** the sample displays that genre's albums with their original covers

#### Scenario: Enlarged covers

- **WHEN** a visitor views Gatefold or the overlapping covers on a double-density screen
- **THEN** each prominent sleeve has at least two source pixels per CSS pixel

### Requirement: Pages for signed-out visitors lead to the landing page
On the sign-in steps, the admission landing, recovery help, account recovery, the account-deleted page and guest pages, the wordmark SHALL link to `/welcome` (DS-120). Pages for signed-in people in the same frame, such as approvals, SHALL keep it plain.

#### Scenario: From sign-in
- **WHEN** a visitor on `/sign-in` activates the wordmark
- **THEN** the landing page opens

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

### Requirement: The landing page leads to Help
The landing page's header, at every width, and its footer SHALL link to Help's home (FR-16.5, DS-120).

#### Scenario: Before joining
- **WHEN** a visitor on `/welcome` chooses Help in the header
- **THEN** Help's home opens
