## ADDED Requirements

### Requirement: Visible system failure summaries follow the interface locale

The desktop SHALL render system failure summaries and blocking guidance from known error or reason identities in the selected interface locale. When no localized source identity is available, the visible system summary SHALL use the existing operation's localized failure context or a localized generic failure message. The corresponding original diagnostic, causes and historical records SHALL remain available for inspection and copying.

#### Scenario: A localized summary preserves source diagnostics

- **WHEN** a failure carries source-language diagnostic text and is rendered in another interface language
- **THEN** the system summary and available recovery controls SHALL use the selected language
- **AND** expanding or copying diagnostics SHALL preserve the original message, available identity and causes

#### Scenario: Domain observations separate localized guidance and source text

- **WHEN** a person reads an acceptance closing observation, a review applicability result, a startup blocker or an unavailable Agent configuration
- **THEN** system status and blocking guidance SHALL follow the selected interface language using the existing phase, state or error identity
- **AND** the original technical text SHALL remain readable in diagnostics or the original observation
