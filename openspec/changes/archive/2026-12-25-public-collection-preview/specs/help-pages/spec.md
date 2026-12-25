## MODIFIED Requirements

### Requirement: Help is organized by what people want to do
Help's pages SHALL be grouped in sections named for goals, such as Start here, Add albums and Share, in a fixed order (FR-16.1, DS-122). Each page SHALL open with its section, its title and a one-sentence answer, say "Needs a computer" when its tasks need one, and close with related pages and the previous and next pages in reading order. Help's home SHALL offer the two pages for someone new and every section with its pages.

#### Scenario: Reading a page
- **WHEN** a visitor opens Your first ten minutes
- **THEN** they see Start here, the title, its answer and "Needs a computer", then the page, related pages, and Previous and Next

#### Scenario: The home
- **WHEN** a visitor opens `/help`
- **THEN** they see "Tonaris Help", "New here?" with What Tonaris is and Your first ten minutes, and a searchable directory grouped by topic

### Requirement: Help's contents follow the page on view
On a computer, Help's contents SHALL sit beside every page including the home, with the current section open and the current page marked. On a phone, a Contents button SHALL open them in a sheet that closes on a choice (DS-122). From 1280 px, a page with two or more sections SHALL show On this page, marking the section in view.

#### Scenario: On a phone
- **WHEN** a visitor on a phone chooses Contents, then a page
- **THEN** the sheet closes and the page opens, and nothing is wider than the screen
