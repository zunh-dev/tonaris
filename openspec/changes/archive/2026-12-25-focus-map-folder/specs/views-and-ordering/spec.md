## MODIFIED Requirements

### Requirement: Collection map

The Collection map SHALL show the person's own active folders in tree order on desktop and phone, with path highlighting, pan, zoom and search (FR-04.5). Show lists SHALL add lists to the map and search. The app SHALL remember this choice per account on the device and count lists either way. Selecting a folder SHALL center it. Selecting the center opens the folder and selecting a list opens the list.

#### Scenario: Follow a branch
- **WHEN** a person opens the map with Show lists on and a nested list in a collapsed folder
- **THEN** the branch leads from their avatar through the folder to the list
- **AND** selecting the folder shows its branches and selecting a list opens it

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
- **WHEN** the whole collection has lists and no folders and Show lists is off
- **THEN** the map explains how to reveal the lists and offers the switch

#### Scenario: Focus a branch and return
- **WHEN** a person selects a folder on the map
- **THEN** the folder moves to the center and only its contents appear in branches, search and totals
- **AND** Back reverses the transition and restores the previous view
- **AND** the path above the map lets the person return to an ancestor or the whole map

#### Scenario: Reach the last folder
- **WHEN** the person centers a folder containing only lists with Show lists off
- **THEN** the lists appear and can be found by name
- **AND** the saved choice stays off when they return

#### Scenario: Empty or removed folder
- **WHEN** the person centers an empty folder
- **THEN** the map identifies it as empty and the center still opens it
- **AND** if the folder leaves the active tree, the map returns to the whole collection
