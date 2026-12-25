## MODIFIED Requirements

### Requirement: Three-pane desktop shell
Signed-in workspace pages SHALL use the three-pane layout of DS-30:
- a sidebar, 240px wide by default, resizable and hideable;
- a flexible main view;
- an inspector that reserves space for an editable list in View and Edit from 1100 px wide (FR-04.4) and otherwise opens on demand.

Each pane is a labelled landmark, so screen-reader users can move between them (Q-02).

#### Scenario: The workspace opens in the shell
- **WHEN** a signed-in person opens the collection root `/c` on a desktop-width screen
- **THEN** the sidebar and the main view are shown side by side, the sidebar shows the Tonaris wordmark, and no inspector takes up space

#### Scenario: Panes are landmarks
- **WHEN** a screen reader lists the landmarks of a signed-in workspace page
- **THEN** it finds the sidebar navigation and the main content, each with an accessible name

#### Scenario: An album opens in an editable list
- **WHEN** an editor opens and closes an album in a wide list
- **THEN** the same column shows List again without moving or resizing the grid

#### Scenario: An album opens in View
- **WHEN** a person opens and closes an album while viewing a list at least 1100 px wide
- **THEN** the list keeps its width, the same albums remain in each row and the panel returns to List
