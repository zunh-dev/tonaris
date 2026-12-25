## MODIFIED Requirements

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
