## MODIFIED Requirements

### Requirement: Shared error presentation exposes basic identity before expansion

Board feedback and embedded execution failures SHALL use the same error component. Its collapsed state SHALL show a title, a bounded summary and the existing numeric error code when available. Additional diagnostic context, technical detail and causes SHALL be expandable and copyable within a bounded scroll area. Presentation SHALL NOT invent an error code for plain text or change execution state. The shared component SHALL default to a compact summary with an explicit expand/collapse disclosure. Expanded content SHALL show the supplied source identity (or explicitly unknown), the state supported by the failure report, and textual guidance. Reported failure SHALL NOT be presented as the current lifecycle state of a task; unconfirmed outcomes SHALL remain unconfirmed. Source and state SHALL NOT be classified from raw error wording. The component SHALL NOT add business recovery, retry, stop or navigation actions; existing diagnostic copying and owner-controlled dismissal SHALL remain available. Toasts SHALL use a neutral surface with a small severity accent, at most 440px wide within the viewport; expansion SHALL preserve width and bound diagnostic scrolling. Constrained Board feedback SHALL retain its local layout and expose the same details.

#### Scenario: Structured failure appears in multiple surfaces

- **WHEN** a structured failure is shown in Board feedback, an execution failure or diagnostics
- **THEN** its numeric code SHALL be visible without expanding details
- **AND** expanding and copying SHALL retain the original diagnostic payload

#### Scenario: A failed step projects its execution failure

- **WHEN** a failed step detail matches the execution failure detail
- **THEN** the step SHALL reuse the execution failure code and payload
- **AND** an unrelated step detail SHALL NOT inherit that code

#### Scenario: Text-only error has no supplied code

- **WHEN** only a plain error message is available
- **THEN** the component SHALL display the bounded message and expandable detail without fabricating a numeric identity

#### Scenario: Compact and expanded feedback share the same report

- **WHEN** a structured failure is presented in a toast or embedded surface
- **THEN** it starts collapsed with title, bounded summary, existing code and accessible diagnostic copying
- **AND** disclosure reveals source, report state, textual guidance and unchanged diagnostics; collapsing does not dismiss the failure or execute any business action
- **AND** expanded toast width remains unchanged and long content scrolls within a bounded region in both themes and narrow viewports

#### Scenario: Unknown source and outcome remain explicit

- **WHEN** a report contains only text or explicitly carries an unconfirmed execution outcome
- **THEN** absent source is shown as unknown, unconfirmed outcome is not described as a completed failure or a running retry, and guidance asks the user to check the owning task state before acting
- **AND** raw wording never establishes a Provider identity or snapshot-timeout cause; existing identifiers, redaction and diagnostic copying remain unchanged
