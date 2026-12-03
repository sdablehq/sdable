# Unified implementation boundaries

## Grouped findings

| Group | Evidence and trigger | Owning repair |
| --- | --- | --- |
| Source identity | `ScopedError` stores category/scopes but no occurrence; repeated frontend construction allocates a new D reference. | Extend the existing Core error factory and envelope; frontend consumes the supplied identity. |
| Propagation fan-out | Exit/coordinator, App update download/install, Preview stop and workspace worker capture a cloned unclassified `ErrorInput` for diagnostics before returning the original input. Startup initialization and Definition failure already capture before their fan-out. Workspace preparation has only one diagnostic sink. | Classify once before observation and propagate the same typed object across the affected fan-out paths; leave the already-correct and single-sink paths alone. |
| Cleanup observations | Project stop, fallback Preview cleanup and final pending check can all report the same resource as separate top-level failures; the existing Project stop result omits the service ID for its per-service failures. | Preserve the actual service ID in the existing stop result and group by Project, Attempt and Service. Independent services remain separate; retries and final pending observations attach only to the same resource. Cleanup orchestration remains unchanged. |
| Failed observation | Preview stop and workspace worker can replace a cleanup failure when writing its diagnostic also fails. | Retain the typed primary and attach the publication failure through existing `handling_failed` / `ErrorInput::combined`; successful work still reports a required publication failure. |
| Failed final reporting | Exit inventory/progress reads can return after failures were collected, dropping them; failure publication only logs a secondary failure. | Preserve the collected report on these existing early-return paths and attach reporting failures to its primary. Reuse the exit-result recovery projection for update and exit consumers. |
| Presentation identity | Unregistered text can resemble a coded presentation, while local cache aliases can conflate local and source IDs. | Only accept registered terminal presentations; keep the local diagnostic cache and source identity association distinct and bounded. |
| Nested diagnostics | Core `handlingErrors` and runtime `causes`/`handlingErrors` remain raw JSON while the component only expands a partial source chain. | Extend the existing presentation model and shared component, preserving distinct relationships. Additional observations must retain their projected JavaScript wrapper causes and handling branches as well as raw data; otherwise collection grouping can discard evidence that exists only outside the envelope. |
| Transparent wrappers | An input carrier was treated as a causal node and then removed by type, also removing terminal text causes. | Keep the native error behind one ownership handle; producers expose its standard cause interface directly. Text and context use the same node with an optional cause. No input-variant filter or message-based deduplication remains. |

## Model and reuse

Use `ScopedError`, `ErrorScope`, `ErrorInput`, `handling_failed`, `AppResponse`, `AppResponseError` and `ErrorProjection`. Reuse standard Rust source chains and runtime worker diagnostics. The previously reviewed Koa/Axum boundary pattern informs terminal reporting; neither supplies cross-projection occurrence identity. UUID v4 is an existing locked dependency and provides opaque identifiers without a global mutable error registry. No additional operation entity is introduced. The existing per-Service stop result adds its already-known optional service ID because the exit consumer must distinguish independently stopped services inside one Attempt; this is a transient result field, not a new durable entity. Result recording remains local to App update, Preview stop and the workspace worker because their state transitions and publication owners differ.

New root factories create an ID. Propagation and clones retain it; rehydration preserves a supplied ID and leaves historical absence explicit. Third-party failures are adapted by the owner once. Worker diagnostics retain typed IDs or assign an identity at their existing error serialization boundary, reusing it for the same caught object and its wrappers. Independent handling failures carry their own identities.

## Persistence

The implementation preserves existing Store DTOs and SQL schemas. Diagnostic data already travels through opaque JSON slots; ID is optional observation metadata and does not change business failure interpretation or become a storage admission requirement. Historical payloads are not modified, synthesized or promoted to a new source format. Verification must demonstrate old/new diagnostic payload round-trip through actual owner readers and committed receipt recovery. Any discovered change to the owner serialization contract or persisted business interpretation requires a separately registered adjacent owner migration before implementation; this proposal does not authorize editing frozen migration sources.

## Batches and ownership

1. Root writes Spec, shared contract decisions, issue grouping and coverage. Backend agent owns Core error contracts, runtime diagnostic identity, Host transport and adjacent tests. Frontend agent owns presentation normalization, shared tree, collection consumers and their tests.
2. Root owns exit operation aggregation and the bounded Host fan-out adaptations (exit/coordinator, app update, Preview stop, workspace worker) after the shared error interface is fixed. The read-only reviewer audits persistence boundaries and final integration independently.
3. Root coordinates serial Cargo verification, relevant Node/browser tests, source-size checks, OpenSpec/coverage and the task-only Git commit. No worker commits or edits another owner's files.

## Evidence limits

Engineering tests, process protocol runs and browser fixtures are recorded separately from installed native App, real Provider/Agent and Human acceptance. Current is not promoted from passing tests. No installed Bundle, live Project data or original diagnostic history is modified by this work.
