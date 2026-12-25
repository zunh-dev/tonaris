## ADDED Requirements

### Requirement: Collection map

The app SHALL offer a radial map of the person's own active folders and lists in tree order, with direct navigation, path highlighting, pan, zoom and name lookup on desktop and phone (FR-04.5).

#### Scenario: Follow a branch
- **WHEN** a person opens the map with a nested list in a collapsed folder
- **THEN** the branch leads from their avatar through the folder to the list
- **AND** opening either item goes to its normal view and Back restores the map view

#### Scenario: Find a crowded item
- **WHEN** a name does not fit in the overview
- **THEN** the person can find the item by name and bring its link into focus
- **AND** fitting the map restores the overview

#### Scenario: Navigate without motion
- **WHEN** a person requests reduced motion and navigates with a keyboard
- **THEN** the map appears without animation and focused links show their paths
- **AND** the avatar opens Collection
