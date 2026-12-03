## MODIFIED Requirements

### Requirement: Module and scenario own stable error identity

Host SHALL assign a stable numeric code and named module/scenario at the earliest boundary that knows the failure semantics. Domain code roots SHALL retain the established Project, Session, Change, Preview, Behavior, Evidence, Acceptance and System allocation. A module adapting untyped dependencies SHALL declare its default error factory once. A native command adapting an untyped dependency SHALL declare its operation scope explicitly; it SHALL NOT claim an inferred lower-level cause. Source-classified errors SHALL preserve their code through outer scopes. Codes SHALL NOT be inferred from text, file paths or line numbers.

#### Scenario: Different operations fail with the same text

- **WHEN** two declared operations return identical untyped failure text
- **THEN** their public failures SHALL have distinct stable scenario codes and retain the original detail

#### Scenario: Typed error crosses another module

- **WHEN** an error with a source-owned code crosses a different operation scope
- **THEN** its original code, source module and scenario SHALL remain unchanged, and the outer operation SHALL only add context

#### Scenario: Update cancellation or uncertain-install restart is rejected

- **WHEN** an update cancellation has a stale confirmation or an explicit uncertain-install restart fails its admission check
- **THEN** the owning operation SHALL return its registered stable error identity and diagnostic detail without panicking during error conversion
- **AND** the error transport SHALL NOT change the update admission, confirmation, or retry semantics
