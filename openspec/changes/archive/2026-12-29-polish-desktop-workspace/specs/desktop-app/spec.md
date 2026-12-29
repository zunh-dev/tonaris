## ADDED Requirements

### Requirement: Desktop sidebar row commands

The desktop sidebar SHALL expose folder and list commands from the row menu, right-click and Shift+F10 acting on the invoked row without changing the open location, and SHALL support 700 ms multi-character tree type-ahead. (FR-01.3, DS-27)

#### Scenario: Create from a sidebar row menu

- **WHEN** the owner chooses New folder from a list's row menu while another location is open
- **THEN** the dialog targets the list's parent folder and leaves the open location unchanged

#### Scenario: Quick color and icon from a row menu

- **WHEN** the owner picks a color from the row Color flyout or chooses an icon from the row Icon picker
- **THEN** the change applies immediately to that row without navigating away

### Requirement: Desktop owner sharing indicators

The desktop owner tree and collection SHALL show direct and inherited people and link sharing indicators resolved against the owner tree. (FR-07.1, DS-133)

#### Scenario: Inherited sharing badge on a nested folder

- **WHEN** a parent folder is shared with people and a child folder is shared by link
- **THEN** a descendant shows both people and link indicators marked as inherited through a folder above

### Requirement: Desktop streaming-service reordering

Desktop Preferences SHALL allow reordering streaming services by dragging rows or pressing Option/Alt with Up or Down. (FR-06.6)

#### Scenario: Reorder services by keyboard

- **WHEN** a user presses Option+Down or Alt+Down on a streaming service row in Preferences
- **THEN** the client saves the updated service order

### Requirement: Desktop pointer transitions

Desktop pointer interactions SHALL use short transitions that continue from their current position on reversal, remain immediate for keyboard navigation and right-click menus, and disable motion when Reduce Motion is enabled. (FR-01.3, DS-131)

#### Scenario: Interrupt an active transition with Reduce Motion

- **WHEN** Reduce Motion turns on while the inspector or sidebar is transitioning
- **THEN** the control snaps to its final state and stops requesting animation frames

## MODIFIED Requirements

### Requirement: Browse desktop Trash

Trash SHALL list the owner's units with deletion dates, expiry dates and former folders, and SHALL filter visible units by name in memory. (FR-01.12, DS-139)

#### Scenario: Browse desktop Trash in the workspace

- **WHEN** the owner opens Trash
- **THEN** the deleted items appear outside the regular tree with their former folder or Trash parent

#### Scenario: Filter desktop Trash by name

- **WHEN** the owner enters a search term in Trash
- **THEN** only matching units remain visible and hidden units are cleared from selection

### Requirement: Pick desktop icons

The client SHALL filter all 120 symbols, suggest icons from the path, let people browse by genre and mark suggestions already used nearby. (FR-01.20, DS-139)

#### Scenario: Pick desktop icons in the workspace

- **WHEN** a person searches by genre
- **THEN** the picker uses the same matches as the web app

#### Scenario: Escape leaves genre browsing before closing the picker

- **WHEN** a person opens Browse by genre, tabs onto a shelf button and presses Escape
- **THEN** the picker returns to the icon grid instead of closing the dialog

### Requirement: Native settings

Desktop SHALL expose all six Settings sections and account actions, and SHALL open Activity as a compact status popover over the current view with a link to the full report. (FR-11.13, DS-141)

#### Scenario: Native settings in the workspace

- **WHEN** a user adds a passkey
- **THEN** the browser opens account settings

#### Scenario: Open Activity popover without leaving the collection

- **WHEN** a user selects Activity or the toolbar sync status
- **THEN** a summary popover opens over the current view and offers View full report when work needs attention
