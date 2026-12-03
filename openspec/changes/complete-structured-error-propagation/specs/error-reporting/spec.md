## ADDED Requirements

### Requirement: Internal failure boundaries preserve available causes
An internal API forwarding a known failure SHALL preserve its structured identity and available causal information until a terminal diagnostic projection. The owning module SHALL adapt an untyped root failure once using the existing declared error scope. A derived summary SHALL NOT replace an available source error. Secondary handling failures SHALL be attached to the original failure without replacing its identity.

#### Scenario: Module failure traverses storage and recovery
- **WHEN** a storage operation fails and crosses preparation, activation, removal or recovery boundaries
- **THEN** the original code, context and available standard Error source chain SHALL reach the command or background snapshot
- **AND** a subsequent cleanup or reporting failure SHALL remain separate handling evidence

#### Scenario: Offline conversion projects its original failure
- **WHEN** the explicitly invoked offline Project converter receives a preflight or publication failure
- **THEN** its existing failure output SHALL preserve the blocker summary and include the original scoped diagnostic and available causes
- **AND** diagnostic projection SHALL NOT retry conversion or discover an implicit user data location

#### Scenario: Registry publication cannot confirm target existence
- **WHEN** Project control publication fails and a subsequent manifest inspection also fails without confirming absence
- **THEN** the original publication failure SHALL remain primary and the inspection failure SHALL be handling evidence
- **AND** companion control files SHALL be preserved for recovery; cleanup SHALL require a definite missing manifest

#### Scenario: Startup observes an already classified failure
- **WHEN** a loader, startup operation or initialization fails with an already classified error
- **THEN** the startup diagnostic SHALL retain its original code and diagnostic data while recording the component and startup operation
- **AND** panic and untyped dependency failures SHALL use their declared startup scopes without changing startup admission or retry behavior


#### Scenario: Failed work retains diagnostics across receipt recovery
- **WHEN** an Agent Turn or Ready request fails with an available structured cause
- **THEN** its existing Action or Ready receipt SHALL retain that diagnostic for later inspection
- **AND** terminal reconciliation, restart and repeated status queries SHALL preserve the source identity without dispatching the operation again
- **AND** storing diagnostics SHALL NOT itself change the business lifecycle outcome or the authority that settles it

#### Scenario: ACP close projection preserves unconfirmed owner and real failure
- **WHEN** an explicit Session stop reaches its normal observation deadline with exact ACP connection responsibilities still unconfirmed
- **THEN** its existing non-success response SHALL identify `closeStatus=unconfirmed`, the original Session, connection instance, observation, phase, reason and complete available remaining items without fabricating a native cause or marking that close phase failed
- **AND** the existing owner SHALL retain the same observation for subsequent stop or continued observation; repeated requests SHALL NOT replay acknowledged notification or completed close effects
- **AND** an actual worker, IO or Provider failure SHALL remain the primary scoped error with its source identity and causes; close observations SHALL add context without replacing existing diagnostics
- **AND** the existing command response and Action receipt projection, persistence and readback SHALL retain the same source code, occurrence and close context without executing the stopped operation again

### Requirement: Runtime process failures retain causal diagnostics
A managed runtime process boundary SHALL transmit available diagnostic causes alongside its failure summary. The Host SHALL retain that payload under the owning operation scope. A process failure SHALL NOT trigger replay or imply successful cleanup.

#### Scenario: Native Preview worker returns a causal failure
- **WHEN** a native Preview worker operation fails with nested causes or an existing structured error
- **THEN** its response SHALL preserve available cause, code and data for the Host consumer
- **AND** the Host SHALL preserve the no-replay failure semantics and reject malformed responses

#### Scenario: Runtime recovery also fails
- **WHEN** runtime recovery fails while handling an earlier failure
- **THEN** both failures SHALL be available in the diagnostic payload
- **AND** the primary cause SHALL remain identifiable

### Requirement: Presentation retains the original failure object
Presentation state SHALL retain an available structured error object through asynchronous loading, event handling and user interaction. Text extraction MAY produce a visible summary but SHALL NOT replace the diagnostic input used by the shared error component and copy action.

#### Scenario: Asynchronous UI consumer receives a structured rejection
- **WHEN** project projections, execution logs, artifacts, chat controls, Agent history, startup diagnostics or exit handling receives a structured rejection
- **THEN** the shared error projection and copy action SHALL retain its code, context and causes
- **AND** a later successful load or explicit retry SHALL clear the failed projection without fabricating recovery

#### Scenario: Structured error survives frontend causal wrapping
- **WHEN** a frontend catch adds operation context to an existing failure
- **THEN** the nested error SHALL remain available through the standard cause mechanism
- **AND** display and copy SHALL derive from the original identity without reclassifying its message

### Requirement: Captured diagnostics survive safe bounded projection
The existing error owner SHALL establish occurrence identity before reading third-party diagnostics and SHALL capture available native cause information once into an owned bounded snapshot while retaining the native error for in-process type inspection. Later context and handling observations SHALL remain visible without revisiting third-party Display, source or getters. Unwindable collection failures SHALL preserve collected evidence and explicitly identify incomplete locations; abort, hangs and forced termination remain outside this guarantee.

Normal Core, Host, Node, IPC, local-log and Human copy exits SHALL consume the same available diagnostic structure under their existing code/data/message envelope without reclassification or replay. MCP Agent-tool exits SHALL follow the [Current diagnostic transport requirements](../../../../specs/error-reporting/spec.md); non-MCP protocols SHALL remain unchanged. A fallback SHALL only mark actual projection failure and SHALL preserve already captured evidence. Unknown transported extensions, non-object data and historical missing identity SHALL remain opaque and unmodified unless new observations require an additive wrapper.

#### Scenario: Native cause reaches local readback and copy
- **WHEN** a real native IO failure passes through its module owner, Host response and local diagnostics
- **THEN** original occurrence, classification, available OS error code, cause and allowed connection/instance/observation/phase/runtime associations SHALL remain inspectable and copyable
- **AND** normal projection SHALL NOT claim incomplete evidence merely because a minimal fallback exists

#### Scenario: Third-party collection fails or repeats
- **WHEN** Display, source or a JavaScript getter throws during diagnostic collection, or the chain is cyclic or exceeds the documented budget
- **THEN** primary identity and already collected evidence SHALL survive with explicit reason, location and omitted count when known
- **AND** subsequent projection SHALL NOT invoke the failed producer again; newly appended context and handling failures SHALL remain visible

#### Scenario: Disclosure and record budgets preserve useful evidence
- **WHEN** diagnostics contain credentials, unrelated request payloads or exceed local record limits
- **THEN** existing secret policy SHALL redact credentials and omit unrelated payloads, retain primary identity, classification, key associations and available deepest cause by value priority, and explicitly report losses
- **AND** UI tree limits SHALL NOT truncate the retained diagnostic data used by copy

#### Scenario: Partial history and later handling remain distinguishable
- **WHEN** a local record is incomplete, rotation interrupts, or a later handling observation cannot be persisted
- **THEN** earlier complete records SHALL remain readable and loss SHALL be explicit without guessing fragment identity
- **AND** current memory SHALL retain later handling observations, old disk data SHALL only add historical attachments, and restart SHALL NOT notify historical failures again
