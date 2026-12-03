## ADDED Requirements

### Requirement: Managed progress uses the selected interface language

Operation and step titles and system status text SHALL be presented in the current interface locale using existing action and step facts. Original diagnostics, output and saved history SHALL remain available in their source language. The display SHALL preserve step identity, dependency and recovery semantics.

#### Scenario: Progress failures and recovery use the selected language

- **WHEN** an English interface presents a failed operation and the user explicitly invokes its existing recovery
- **THEN** the failed and recovering steps SHALL use English system copy
- **AND** their original diagnostic and execution history SHALL remain readable without rewriting their source records
