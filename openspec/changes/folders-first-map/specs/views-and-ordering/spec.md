## MODIFIED Requirements

### Requirement: Collection map

The app SHALL offer a radial map of the person's own active folders and lists in tree order, with direct navigation, path highlighting, pan, zoom and name lookup on desktop and phone (FR-04.5). The map SHALL show folders by default. Show lists SHALL include lists in the layout and map search on desktop and phone. The app SHALL remember the choice per account on this device and count lists in either view.

#### Scenario: Follow a branch
- **WHEN** a person opens the map with Show lists on and a nested list in a collapsed folder
- **THEN** the branch leads from their avatar through the folder to the list
- **AND** opening either item goes to its normal view and Back restores the map view

#### Scenario: Find a crowded item
- **WHEN** a name in the current view does not fit in the overview
- **THEN** the person can find the item by name and bring its link into focus
- **AND** fitting the map restores the overview

#### Scenario: Navigate without motion
- **WHEN** a person requests reduced motion and navigates with a keyboard
- **THEN** the map appears without animation and focused links show their paths
- **AND** the avatar opens Collection

#### Scenario: Browse folders first
- **WHEN** a person first opens a map with folders and lists
- **THEN** only folders branch out from the avatar and appear in map search
- **AND** folder counts include their lists

#### Scenario: Reveal lists and return
- **WHEN** a person turns on Show lists and opens a list
- **THEN** returning to the map keeps the lists visible
- **AND** turning the switch off fits a map of just the folders again

#### Scenario: Only lists
- **WHEN** the person has lists and no folders and Show lists is off
- **THEN** the map explains how to reveal the lists and offers the switch
