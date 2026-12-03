## ADDED Requirements

### Requirement: Managed mode controls use the selected interface language

The Board controls, capacity dialog, prepared marker, adoption reasons, task status and managed operation feedback SHALL render system copy and accessible names in the current interface locale. The UI SHALL derive actions and eligibility from existing managed mode facts.

#### Scenario: Managed mode failure and retry use the selected language

- **WHEN** the interface is English and a managed operation or read fails
- **THEN** the visible failure and existing recovery or retry action SHALL appear in English
- **AND** explicit retry SHALL continue through the existing operation or read boundary with its source diagnostic intact
