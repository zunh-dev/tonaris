## MODIFIED Requirements

### Requirement: Collection views are grids for the keyboard and assistive technology
In Grid and Rows, each collection view SHALL be an ARIA grid (FR-04.3) that states its full number of rows (and of columns for cards), even when only some are rendered (DS-115). The keys move focus between cells:
- the arrows
- J and K, for the next and previous row
- Home and End, within the row
- ⌘Home and ⌘End, to the first and last
- Page Up and Page Down.

Enter on a folder or list SHALL open it.

#### Scenario: Walking the grid of cards
- **WHEN** an owner focuses the first card of a list in Grid and presses → then ↓
- **THEN** focus moves to the second card, then to the card below it

#### Scenario: Rows by keyboard
- **WHEN** an owner focuses the first row of a folder's view and presses J then Enter
- **THEN** the second folder or list opens

### Requirement: View options set a view's presentation
Every collection view SHALL offer Display on desktop and a View options button on mobile (FR-05.2, DS-49). The options also open with `V` and cover
- the sort
- the direction, disabled for manual order
- for lists and Unsorted, the grouping
- the layout.

"Use account defaults" SHALL clear the view's remembered choices, and "Save as my default" SHALL make its choices the account defaults. Choosing options SHALL work offline.

#### Scenario: Opening with V
- **WHEN** an owner presses V in a list
- **THEN** the list's View options open, with its current sort, direction, grouping and layout chosen

#### Scenario: Direction for manual order
- **WHEN** an owner chooses Manual in View options
- **THEN** the direction can't be changed

### Requirement: A card shows the album open in the inspector
In a grid of album cards, the card of the album the inspector shows SHALL stand out: an accent ring around its cover, set a little apart from it, and its title in the accent color (FR-05, DS-22, TON-167). Every other card SHALL look as before, and opening another album SHALL move the mark to its card.

#### Scenario: Opening an album from its card
- **WHEN** an owner viewing a list as cards clicks the card of 'Houses of the Holy'
- **THEN** that card's cover has the accent ring and its title the accent color, and no other card has them

#### Scenario: Closing the inspector
- **WHEN** the owner then presses Esc
- **THEN** no card has the ring or the accent text

### Requirement: A card labels releases other than studio albums
An album card's caption SHALL carry a small label naming its release type when that type is EP, Single or Compilation, and "Live" when the album is live, joined as in "Compilation · Live" (FR-05.9, DS-22, TON-167). An album of type Album, or of unknown type, that isn't live SHALL have no label. Guest pages' grids SHALL show the same labels.

#### Scenario: A live compilation and a studio album
- **WHEN** a list viewed as cards holds the live compilation 'How the West Was Won' and the album 'Houses of the Holy'
- **THEN** the first card's caption reads "Compilation · Live", and the second has no label

#### Scenario: An EP on a guest page
- **WHEN** a guest views a shared list as a grid, holding the EP 'Feel Good Lost'
- **THEN** its caption reads "EP"

#### Scenario: On a phone
- **WHEN** a person on a phone views a list holding a live album as cards
- **THEN** its caption reads "Live", and the page is no wider than the screen

## ADDED Requirements

### Requirement: Personal artwork for a view

A person SHALL be able to pick artwork from a list or folder on desktop, change its crop or keep only its color (FR-04.3). The account SHALL store the album reference and presentation choices. The view SHALL resolve artwork from visible albums only.

#### Scenario: Another session

- **WHEN** a person chooses a cover and crop and opens the same list in another session
- **THEN** the header uses that cover and crop while the album remains available

#### Scenario: A cover leaves the list

- **WHEN** a saved cover no longer belongs to the view
- **THEN** the header uses another available cover or a neutral background

### Requirement: Gatefold in album views

Lists and Unsorted SHALL offer Gatefold alongside Grid and Rows (FR-04.3). The view SHALL show the active cover, album details and service destinations, and let people navigate the ordered albums by keyboard and touch. The header artwork SHALL stay stable across selection changes.

#### Scenario: A long list

- **WHEN** a person chooses Gatefold and advances beyond the first visible covers
- **THEN** the selector follows the active album and the list palette stays the same

### Requirement: Gatefold preferences

Gatefold SHALL follow personal presentation, including defaults and remembered choices (FR-05.2, FR-11.7). Guest choices SHALL last one visit.

#### Scenario: A saved layout

- **WHEN** a person chooses Gatefold for a list and reloads it
- **THEN** that list opens in Gatefold and the folder still uses its own layout

### Requirement: Album editing keeps context

The desktop editor SHALL keep artwork URL and Find directly available and preserve grid cover size when opened (FR-04.1).

#### Scenario: Selecting a cover

- **WHEN** a person opens a grid album in Edit mode
- **THEN** the inspector shows its artwork controls and the remaining cards retain their size
