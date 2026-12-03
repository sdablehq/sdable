## MODIFIED Requirements

### Requirement: Shared error presentation exposes basic identity before expansion

Every newly reported application failure SHALL use one application-level notification surface by default. A failure MAY additionally remain in its existing diagnostic or recovery surface when that context is needed; such retention SHALL NOT suppress its notification. Notifications and retained diagnostics SHALL reuse the shared error presentation. The collapsed presentation SHALL show a bounded summary and the existing numeric error code when available, with an immediately reachable copy action. Additional context, technical detail and causes SHALL remain expandable and copyable within a bounded scroll area. Presentation SHALL NOT invent an error code for plain text or change execution state.

#### Scenario: Structured failure appears in multiple surfaces

- **WHEN** a structured failure is shown as an application notification, an execution failure or diagnostics
- **THEN** its numeric code SHALL be visible without expanding details
- **AND** expanding and copying SHALL retain the original diagnostic payload

#### Scenario: A failed step projects its execution failure

- **WHEN** a failed step detail matches the execution failure detail
- **THEN** the step SHALL reuse the execution failure code and payload
- **AND** an unrelated step detail SHALL NOT inherit that code

#### Scenario: Text-only error has no supplied code

- **WHEN** only a plain error message is available
- **THEN** the component SHALL display the bounded message and expandable detail without fabricating a numeric identity

## ADDED Requirements

### Requirement: Shared failure boundaries report application errors by default

Application command, authoritative result observation and frontend failure boundaries SHALL report newly exposed failures through one terminal presentation contract. Coverage SHALL include command rejection, nonzero error envelopes, asynchronous execution failure after admission, failed reads or subscriptions, startup and recovery failures, Agent execution failures, and frontend operation or unhandled failures. Notification SHALL NOT require an opt-in at each page or component. Error construction, propagation and formatting SHALL remain free of presentation side effects; the terminal application boundary SHALL preserve and rethrow available original errors when its existing caller contract requires rejection.

A successful transport response SHALL NOT hide a failure explicitly represented by its owning result contract. Result adapters SHALL consume known authoritative failure fields and existing request or execution identity, rather than scanning arbitrary payloads or inferring failure from text. Normal cancellation, unmet capabilities, unsubmitted input constraints and internally recovered control flow SHALL NOT be reclassified as errors. An explicit non-MCP user submission rejected by validation SHALL report that failure. The [Current MCP classification and reporting requirements](../../../../specs/error-reporting/spec.md) SHALL govern the MCP cases in the command, Agent-result, Preview, asynchronous and retained-diagnostic scenarios below.

#### Scenario: A caller has no local notification code

- **WHEN** a caller using a shared application command boundary receives a native rejection or a nonzero failure envelope
- **THEN** one application notification SHALL be published without notification code in that caller
- **AND** caller recovery and retained diagnostics SHALL still receive the original error

#### Scenario: An admitted Preview operation later fails

- **WHEN** Preview start or stop returns an accepted execution identity and that execution subsequently fails
- **THEN** its original failure SHALL produce a global notification even when the command promise resolved successfully
- **AND** its execution receipt, steps and recovery controls SHALL remain available without replaying the operation

#### Scenario: A current failure is recovered by exact observation

- **WHEN** a current operation fails before its first event is observed, while its initiating view is absent, or during an event-delivery gap
- **THEN** the application observer and identity-bound reconciliation SHALL report its authoritative failure once
- **AND** an unrelated latest or historical execution SHALL NOT be substituted for the current operation

#### Scenario: The first startup diagnostic read precedes a Host update

- **WHEN** Host commits a changed application preparation diagnostic snapshot, including diagnostics added after entering Running
- **THEN** Host SHALL publish the existing diagnostic change event after the updated snapshot is readable
- **AND** application observers SHALL subscribe before their initial read and reconcile a change even when that read is still in flight
- **AND** repeat observations of the same source SHALL produce one notification and SHALL NOT reopen it after dismissal, delay readiness, or replay startup work

#### Scenario: A result carries a failure despite successful transport

- **WHEN** a current StartupTest, preparation, exit, Agent or other supported authoritative result explicitly carries a failed outcome
- **THEN** its owning adapter SHALL report its available original failure through the shared notification contract
- **AND** transport success, persistence or a retained diagnostic surface SHALL NOT suppress notification

#### Scenario: A new read or subscription fails

- **WHEN** a foreground or background read or subscription newly fails
- **THEN** the shared boundary SHALL report that failure while preserving available data and its existing recovery controls
- **AND** a repeated observation of the same source failure SHALL NOT create another notification
- **AND** an independent later failure SHALL remain reportable even when its text and code match

#### Scenario: A frontend operation or exception fails

- **WHEN** a browser operation, an explicit validation submission, a caught render exception or an unhandled frontend failure reaches its owning boundary
- **THEN** its available original error SHALL reach the common notification surface
- **AND** shared reporting SHALL NOT discard drafts, replace the primary error, recursively report itself or automatically retry work

### Requirement: Application notifications distinguish warnings from errors

The shared application notification boundary SHALL project reportable failures as Error or Warning based on the affected workflow, availability of a safe recovery path, and certainty of the outcome. A failure of required preparation, a failed requested business operation, an uncertain write or cleanup, and failures with unknown impact SHALL default to Error. An owner-confirmed failure of optional discovery, inspection, or background checks with a retained state or retry path SHALL use Warning. The severity SHALL NOT change error identity, eligibility, results, or recovery and SHALL NOT be inferred from message text or numeric error code. Both severities SHALL share the existing queue and diagnostic controls.

#### Scenario: Optional Agent catalog discovery degrades only its capability

- **WHEN** a current Agent catalog discovery or retry fails while the project can still be used
- **THEN** the application SHALL present one Warning with the original diagnostic, and Settings SHALL retain that Agent's failure and retry
- **AND** stale discovery results and expected authentication or shutdown outcomes SHALL NOT generate notifications

#### Scenario: Recoverable required work is still an Error

- **WHEN** required App or Project preparation, a requested business operation, or its recovery fails
- **THEN** the application SHALL present an Error even if a retry is available
- **AND** optional update checks and independently recoverable secondary reads SHALL use Warning, while unknown failures retain Error

#### Scenario: Warning and Error share the notification queue

- **WHEN** the same reportable failure is observed through multiple boundaries, including an explicit model refresh response and Host diagnosis
- **THEN** the application SHALL preserve the same occurrence and diagnostic, update a stronger explicitly reported severity in place, and avoid duplicate notifications
- **AND** Warning and Error SHALL be distinguishable by label and style and follow the existing queue, copy, and dismissal behavior

### Requirement: Application error notifications are independent of their initiating views

The application SHALL provide one top-centered notification viewport outside page and dialog layout. Its reporting lifecycle SHALL be application-owned and SHALL accept early failures before the visual outlet mounts. Notification SHALL remain available before or after the initiating component unmounts. An error notification SHALL remain until explicitly dismissed or cleared by its owning explicit action. Closing a notification SHALL NOT clear persisted failure, unblock work, confirm Human intent or run a retry.

The surface SHALL show at most three notifications simultaneously and retain additional notifications for presentation after visible notifications are dismissed. Notifications SHALL NOT take focus from current input. Navigation, rerendering and successful background refresh SHALL NOT create or clear notifications. Reporting SHALL retain source identity and diagnostic evidence across response, event and exact read observations, including after a notification is dismissed. This presentation memory SHALL NOT become persistent business state or a cross-restart notification inbox. Publication SHALL occur imperatively at the owning failure boundary. A retained error property, render, effect or view callback SHALL NOT become a second notification producer. Preview SHALL retain only state required for rendering, operation admission and recovery; historical failure payloads SHALL remain in execution or diagnostic views.

#### Scenario: An error occurs inside a constrained panel or dialog

- **WHEN** an application error occurs in a clipped panel or an open dialog
- **THEN** a notification SHALL appear in front of those surfaces at the top of the application viewport without occupying their layout
- **AND** its close, copy and diagnostic controls SHALL be reachable at narrow widths and in either theme

#### Scenario: The initiating component closes during an operation

- **WHEN** an operation publishes its failure before or after its initiating component unmounts
- **THEN** the application notification SHALL remain available independently of that component
- **AND** viewing or closing it SHALL NOT repeat the operation

#### Scenario: A failure precedes the visual outlet

- **WHEN** a new application startup or operation failure reaches the report boundary before the notification viewport mounts
- **THEN** the initialized report boundary SHALL retain it for presentation when the viewport becomes available
- **AND** rendering it SHALL NOT execute startup or the failed operation again

#### Scenario: Human dismisses and explicitly retries

- **WHEN** Human closes an error notification and explicitly retries the operation
- **THEN** the operation SHALL retain its existing admission and recovery behavior
- **AND** a successful action SHALL NOT emit an error; a new failure SHALL be reportable again even when its category and text match the previous failure

#### Scenario: One source failure is reported more than once

- **WHEN** response, event or exact-read observations carry the same explicit source error ID
- **THEN** the application SHALL present one notification and retain additional diagnostic observations
- **AND** later observation of that same failure after dismissal SHALL NOT reopen it
- **AND** distinct source IDs or missing source IDs SHALL NOT be merged by text or category alone
- **AND** a known request or execution relationship MAY prevent duplicate publication of its same legacy result without inventing a source error ID or merging independent failures

#### Scenario: Independent failures exceed the visible notification limit

- **WHEN** more than three independent application failures remain undismissed
- **THEN** at most three notifications SHALL be visible without discarding the remaining failures
- **AND** dismissing visible messages SHALL allow remaining messages to be viewed without repeating their operations
- **AND** arrival of the failures SHALL NOT move input focus

#### Scenario: Background refresh follows a reported failure

- **WHEN** a notification is active and its former component successfully refreshes data, changes route or unmounts
- **THEN** that presentation change SHALL NOT clear the notification or publish the old failure again
- **AND** explicit dismissal or the owning action's explicit clearing SHALL remain available

### Requirement: Persistent diagnostic retention adds context without suppressing notification

Historical execution and Agent failures, blocked loading, startup/storage preparation, exit recovery, submitted field validation and diagnostic-copy recovery SHALL retain their existing context and recovery controls when those controls or facts remain needed. Every new reportable application failure in such a surface SHALL still follow the default notification contract. MCP retention SHALL follow the [Current reporting eligibility requirements](../../../../specs/error-reporting/spec.md). No per-component silent-error exception SHALL be introduced merely because a diagnostic is retained.

Successfully reading or reopening historical diagnostics SHALL NOT itself create a new failure notification. An initial authoritative snapshot of a current startup, preparation or recovery request MAY be its first failure observation and SHALL report that current failure. Normal data reads SHALL NOT rewrite historical identities or invent occurrence relationships.

#### Scenario: Human reopens historical or blocked work

- **WHEN** Human reopens a retained failed execution or a view blocked by an already observed failure
- **THEN** the original diagnosis and available recovery controls SHALL remain visible in the view
- **AND** reopening it SHALL NOT announce the historical failure as a new notification

#### Scenario: A current blocked request is first observed through a snapshot

- **WHEN** the current startup, preparation, opening or recovery request has failed before its first UI snapshot arrives
- **THEN** the application SHALL report that request's failure once and retain the blocking diagnosis and recovery controls
- **AND** subsequent snapshots of the same failure SHALL NOT create new messages or imply recovery

#### Scenario: A new failure occurs while a diagnostic remains visible

- **WHEN** an explicit operation, a new read or an authoritative execution result fails while a retained diagnostic is visible
- **THEN** the new failure SHALL use the global notification surface
- **AND** the retained facts and recovery controls SHALL remain owned by their existing domain

#### Scenario: Diagnostic copying fails and Human recovers

- **WHEN** Human attempts to copy a diagnostic and clipboard access fails
- **THEN** that new copy failure SHALL use the common report boundary without replacing the original error
- **AND** selectable original diagnostic text and explicit copy retry SHALL remain available
- **AND** presenting the copy failure SHALL NOT itself trigger another copy or recursive notification

#### Scenario: Preview reopens after an application restart

- **WHEN** the application starts again and Preview reads an already failed Service, Preview or execution snapshot
- **THEN** it SHALL retain the recorded status and existing diagnostic access without publishing a new notification or rendering that historical error in the Preview picture
- **AND** a failure of the new read itself SHALL still be reported at the application command boundary

#### Scenario: Preview failure delivery has no component callback path

- **WHEN** a current Preview command rejects or its admitted execution fails before or after the view unmounts
- **THEN** the application boundary SHALL publish its failure once, without copying it through Preview error properties, notification state or an onError callback
- **AND** dismissal and remounting SHALL NOT republish it; an explicit retry that produces a new source failure SHALL remain reportable
