## MODIFIED Requirements

### Requirement: Gatefold in album views

Lists and Unsorted SHALL offer Gatefold alongside Grid and Rows (FR-04.3). The view SHALL show the active cover, album details and service destinations, and let people navigate the ordered albums by keyboard and touch. The header artwork SHALL stay stable across selection changes. The active cover SHALL keep its shape and position on hover.

#### Scenario: A long list

- **WHEN** a person chooses Gatefold and advances beyond the first visible covers
- **THEN** the selector follows the active album and the list palette stays the same

#### Scenario: A pointer crosses the active cover
- **WHEN** a person moves the mouse across the Gatefold cover
- **THEN** the cover remains flat and the person can still open it

### Requirement: The list inspector keeps editing controls above statistics
The wide List panel SHALL offer counts, a collapsible decade chart and the last opened album in View and Edit (FR-04.4). Only Edit SHALL show list editing and header controls before review and counts (FR-04.2).

#### Scenario: Review an incomplete list
- **WHEN** an editor chooses missing artwork or links
- **THEN** the panel offers the affected albums and counts update after edits

#### Scenario: Navigate a list
- **WHEN** the person chooses a decade
- **THEN** the view shows the first matching album in display order, and the chart counts each album once using its recording start year or otherwise its release year

#### Scenario: Return from an album
- **WHEN** the person closes an album
- **THEN** List offers to reopen it while it belongs to that list and shows total albums, live albums and the range of chronological years

#### Scenario: Browse without editing
- **WHEN** a person switches from reviewing missing details to View
- **THEN** the read-only List summary replaces Review, with decade navigation and no editing actions
