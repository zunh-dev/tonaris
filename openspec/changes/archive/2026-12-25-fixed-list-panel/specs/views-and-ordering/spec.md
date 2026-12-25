## ADDED Requirements

### Requirement: The list inspector keeps editing controls above statistics
The wide List panel SHALL show list editing and header controls before review, counts and the collapsible chart (FR-04.4).

#### Scenario: Review an incomplete list
- **WHEN** an editor chooses missing artwork or links
- **THEN** the panel offers the affected albums and counts update after edits

#### Scenario: Navigate a list
- **WHEN** the person chooses a decade
- **THEN** the view shows the first matching album in display order, and the chart counts each album once using its recording start year or otherwise its release year

#### Scenario: Return from an album
- **WHEN** the person closes an album
- **THEN** List offers to reopen it while it belongs to that list and shows total albums, live albums and the range of chronological years
