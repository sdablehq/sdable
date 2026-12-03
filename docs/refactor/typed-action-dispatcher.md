# Typed Action Dispatcher

`ActionExecution` is the only durable model for actions that are explicitly classified as tracked. The current tracked set is Define Change, Implement Change, Verify Candidate, Approve & Run, Accept Change, Agent Turn, Preview Capture, Evidence admission, and Stop All. Instant settings and project-management commands still use the common command envelope, but must not claim tracked progress until they have a real ActionExecution producer and presenter. Domain stores remain authoritative for Change, Session, Evidence, Candidate, Preview, and Acceptance facts.

## Boundaries

- `src/actions/dispatcher.ts` owns frontend intent registration and handler dispatch.
- `crates/sdable-core/src/action.rs` owns action identity, status, frozen steps, presentation, error code, recovery metadata, and persistence.
- `src-tauri/src/control_plane/mod.rs` is the Host adapter that persists `ActionExecution` before work starts and after each transition.
- `ActionJournal` is a diagnostic sidecar. It records a secret-free identity/status projection plus a digest proving whether technical detail existed; it never stores raw step, failure, or conversation text and is never folded back into product state.
- Components publish intents. They do not call native action commands directly.
- Pure UI state such as tab, drawer, selection, and hover is not an Action.

## Registration

Every tracked action declares one presentation:

- `none`: no progress surface.
- `inline`: progress appears at its originating control or in Chat.
- `dialog`: the generic ActionExecution dialog follows the registered steps from start through terminal receipt.

Being multi-step does not automatically imply a dialog. Presentation is an explicit registry decision made before execution begins.

## Failure contract

- `0` is success in the command envelope.
- Every frontend-reachable failure carries a numeric code. Source-classified errors preserve that code across scopes. Each fallible native command explicitly declares its operation scope when adapting existing string-producing dependencies; this identifies the failed operation without claiming a lower-level cause. The Host no longer implicitly converts strings to `90001`. Only unclassified frontend/transport failures use that fallback. No code is inferred from error text.
- `crates/sdable-core/src/error/catalog.json` owns codes, module/scenario identities and localized descriptions; both Rust and frontend consume it. `ErrorScope` constructs failures without ambient mutable state. Module-owned error variants (Preview integration and the existing Project Registry errors) classify at the source and preserve Rust `Error::source`. Command scopes add context without replacing an existing identity.
- Native rejection serializes through `CommandError` into the existing code/data/message envelope. Agent-facing `AppResponse` adapters require an explicit scope and retain the same identity. Startup diagnostics carry source-owned codes. Known preflight or configuration-test results remain their existing admission data, not exceptions.
- The ten-thousands digit is the domain: `2` Project, `3` Session, `4` Change, `5` Preview, `6` Behavior, `7` Evidence, `8` Acceptance, `9` System.
- `src/lib/errorCatalog.ts` projects the shared catalog for frontend lookup; it does not maintain a second code or message registry.
- Cheap prerequisite facts are resolved before dispatch. A control remains enabled when the click can open an existing Agent, reconnect or create Mainline, or route into Agent/environment intake. Controls are disabled only for true in-flight exclusion or another state in which the same intent cannot yet be accepted.
- `ExecutionPreflight` retains its own structured blocker set. It is admission data, not a generic error-code envelope.
- OpenSpec validation misses and Candidate Gate nonzero results are `needsInput` ActionExecution results delivered to the Agent for correction. Failure to start the validator or gate runner is a coded system failure.
- The Board error banner is the compact fallback for failures without a more precise operation surface.
- Diagnostics are bound either by the banner's incident id or an explicit ActionExecution id; they never select an unrelated "latest failure". They expose code, failed phase, scoped identities, Apple Containerization observations, and redacted technical detail. There is no Developer Mode.

## Approve & Run resolution

One click resolves in this order:

1. an active Agent turn opens its exact Session;
2. a disconnected Mainline opens, reconnects, and continues;
3. an absent but configured Mainline is created by the Host execution plan;
4. missing Agent or environment prerequisites open the corresponding intake surface;
5. only an admitted request executes Approve & Run.

The control is never disabled merely because Mainline does not exist or the environment needs setup.

## Replacement rule

There is no Operation or ControlEvent compatibility path. The Host reads only `action-executions.json` and appends only `action-journal.jsonl`. If legacy `operations.json`, `interaction-journal.jsonl`, or Session `operation` message parts are found, the Host moves the original bytes under `retired/interaction-v1/` with an explicit retirement receipt and starts the new model without interpreting or migrating them. Old components, schemas, aliases, and dual writes remain unreachable.
