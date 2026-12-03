## ADDED Requirements

### Requirement: Destructive confirmations identify what is removed

The confirmation SHALL identify the affected data in its title, body and confirmation action.

#### Scenario: English confirmation distinguishes Delete from Remove

- **WHEN** an English interface presents Delete or Remove confirmation
- **THEN** Delete SHALL explain that execution data and conversations are removed and the plan remains
- **AND** Remove SHALL explain that the plan and its record are permanently removed
