## ADDED Requirements

### Requirement: A failure occurrence retains its source identity

The existing error owner SHALL create one opaque `errorId` when a new failure first enters its owned error model. Error codes SHALL continue to classify categories. Cloning, causal wrapping, outer scopes, command responses, events, receipts and Agent tool projection SHALL preserve a supplied occurrence identity. A new failed execution or independent handling failure SHALL receive its own identity. Existing operation, request and receipt identities SHALL retain their own correlation role.

#### Scenario: One source failure reaches multiple consumers
- **WHEN** one scoped failure is cloned, wrapped and projected through native response, background observation and an Agent tool result
- **THEN** every projection SHALL retain the same source `errorId`, code and available diagnostic evidence
- **AND** observation and presentation SHALL NOT create a replacement source failure

#### Scenario: A new attempt fails with identical text
- **WHEN** a later actual execution produces a new failure with the same code and message
- **THEN** it SHALL have a distinct `errorId` and SHALL NOT be merged with the earlier failure on text or code alone
- **AND** an independent recovery failure SHALL retain its own identity under the primary failure

#### Scenario: Historical diagnostics are read again
- **WHEN** an existing stored diagnostic envelope is read or rehydrated
- **THEN** a supplied source ID SHALL survive repeated reads and restart
- **AND** an envelope without an ID SHALL remain readable without rewriting history or inventing a source relationship from its contents
- **AND** existing opaque diagnostic slots SHALL retain their original owner format, business fields and failure outcome

### Requirement: Final observation preserves the primary failure and its handling evidence

Propagation SHALL preserve a structured failure without independently presenting it. The operation that owns final reporting SHALL aggregate its failure observations. Repeated observations of one explicit source identity SHALL be presented once within that reporting collection while retaining available diagnostics. A failed cleanup retry SHALL remain a separate nested handling failure. A final unresolved-resource observation SHALL attach to that resource's already observed failure instead of creating another independent failure; an unobserved unresolved resource SHALL still produce a failure. This reporting rule SHALL NOT change cleanup execution, retry admission or success criteria.

#### Scenario: Exit observes cleanup failure and unresolved cleanup
- **WHEN** a resource fails to stop, its fallback cleanup also fails and final reconciliation still finds it pending
- **THEN** the final exit report SHALL retain the first failure with the retry failure nested and the pending observation attached
- **AND** independently stopped services within one Attempt SHALL remain separate using the Service identity supplied by the stop owner
- **AND** later inventory, progress or publication failures SHALL retain already collected failures with the new reporting failure attached; existing early-return and cleanup admission rules SHALL remain unchanged
- **AND** the existing failed-exit state SHALL remain authoritative

#### Scenario: The same occurrence arrives through response and event
- **WHEN** a final reporting surface receives two projections with the same explicit source ID
- **THEN** it SHALL render one primary error and retain their available diagnostic evidence
- **AND** failures with different IDs or without a source ID SHALL NOT be collapsed solely because their text or codes match

### Requirement: Shared error presentation exposes a bounded nested failure tree

The shared error component SHALL show the primary summary and category code with an immediately reachable copy action. Details SHALL expose a supplied source error ID separately from a local diagnostic reference. Causes and failures during handling SHALL retain their different meanings and support independent hierarchical expansion with matching node identity, code and detail. Raw diagnostic data SHALL remain available behind its own disclosure. Rendering SHALL bound depth, breadth and cycles without discarding the full available serialized payload from diagnostic copying. All visible and copied diagnostic text SHALL use the existing redaction policy.

#### Scenario: A nested handling failure has its own cause
- **WHEN** a primary failure includes a cause chain and a cleanup failure that itself contains another cause or handling failure
- **THEN** each branch SHALL be expandable independently and label causes separately from handling failures
- **AND** each supplied ID and code SHALL stay attached to its own node
- **AND** copying from the collapsed primary SHALL retain the full available redacted diagnostic payload regardless of expansion

#### Scenario: Deep or cyclic diagnostics are presented
- **WHEN** diagnostic input contains deeply nested, repeated or cyclic objects
- **THEN** the tree SHALL remain bounded and indicate omitted branches without blocking the surface
- **AND** raw payload retention and clipboard failure/retry behavior SHALL continue to follow the shared diagnostic contract

#### Scenario: Text leaves and native causes survive shared projection
- **WHEN** a plain-text cause, a native dependency error or an already classified error crosses contextual wrapping, Host response, diagnostic rehydration and a final consumer
- **THEN** each available causal node SHALL remain reachable through the common cause relation, including a terminal text node with no further cause
- **AND** input adaptation SHALL NOT become an additional diagnostic node or require consumers to distinguish input variants
- **AND** propagation SHALL retain an existing source identity and native error type; handling failures SHALL remain separate from causal failures

#### Scenario: Optional diagnostic metadata is absent
- **WHEN** an otherwise valid historical or current error omits optional occurrence identity or supplementary diagnostic fields
- **THEN** it SHALL remain a valid error and retain all supplied cause and handling information
- **AND** absence of optional metadata SHALL NOT make that metadata a required discriminator or create a fabricated identity
