## Ownership

The Session Controller owns committed Turn facts and live ownership. The Git preparation owner still validates the exact caller and acquires the existing write lease. Core owns immutable Ready submission identity and WorkRound records. The Host WorkRound coordinator interprets these facts in one ordered handoff; a notification is a wakeup, not a result. Review remains an independent, read-only execution, and Core alone forms Ready.

## Recovery

Play re-reads the same facts. A saved formal Review settles by its own input; a released worker with an admitted request never goes back to implementation. A repeated wakeup or tool request must converge on the original identities. Stop, pause and incompatible inputs retain their existing authority. No periodic watcher or second durable state is introduced.

## WorkRound reconciliation refinement

The bounded inspection found five related dependencies:

| Observation / trigger | Evidence and owner | Unified treatment |
| --- | --- | --- |
| A completed receipt's prose can reject an admitted request | `ActionExecution::permits_accepted_review` compares `result_reason`; used by Review admission, result and Ready consumption | Treat the bound WorkRound request as the lifecycle source; retain exact execution ownership, cancellation, Turn and input checks. No display text participates. |
| A known Project is rediscovered across open databases | Ready dispatch drops Change scope before preparation | Carry Project/Change through preparation and read the exact receipt in that repository. |
| Review preparation builds Session/Accept presentation | `implement_change_runtime_for_execution` calls `load_change_runtime` | Read Ready's Change/Attempt, lifecycle fences and execution facts under one owner snapshot; share the Core capability predicate with Runtime. |
| Current-round decisions hydrate history | release, dispatch ordinal/fingerprint, reviewer recovery and Turn admission load `RoundStore` | Read the current round, latest predecessor and selected handoff through indexed owner reads. Mutation owners retain their atomic domain edits. |
| Play and release interpret submissions separately | `playback::play`, `settlement::after_worker_turn` and the Ready completion callback | One reconciliation entry reads current facts under the Change lock; completion, release, Play and notifications only wake it. A continue without a formal Review preserves incomplete worker handoff; saved Review results retain their existing settlement. |

Mature-model comparison: Kubernetes controllers observe authoritative current state and drive a bounded next action (https://kubernetes.io/docs/concepts/architecture/controller/). Sdable already has a local Coordinator, durable domain records, stable dispatch identities and final Turn admission. Reuse that execution model without introducing a queue service, persisted derived phase or periodic watcher. The process-local goal settlement fence remains necessary for worker failures without an admitted submission: failure classification must settle before automatic recovery. It must not qualify an admitted Ready or make its review depend on receipt prose.

Implementation order: Core scoped reads and Ready qualification, Host scoped preparation, shared Coordinator reconciliation, then scenario tests and Host probes. Existing Turn ownership, write exclusion, pause admission, material recheck, bounded worker/reviewer recovery and default restart pause remain authoritative. Storage representation is unchanged. This development remains externally/manual governed; neither tests nor commit imply Human Accept.

The end-to-end probes also exposed a bounded execution constraint in the unified async call chain: large inline futures exceeded the default worker-thread stack at task submission and at the shared Worker admission wrapper. Work and settlement futures are boxed at the two task producers; the shared reconciliation decision and submission branch return heap futures, and `admit_worker` directly returns a boxed goal future. This bounds the inline state propagated through Play, release, Review continuation and startup. This changes allocation at the existing ownership boundaries, not scheduling, persistent state, thread-stack configuration or admission policy.


## Worker admission and Rail membership

Manual startup and Coordinator rotation use the existing Intent Session preparation. Once preparation succeeds, one Project SQLite transaction writes the Session and its WorkRound binding, using the same persistence pattern as Reviewer admission. The existing WorkRound reducer validates replacement and preserves the latest predecessor's progress for rotation. The first Turn consumes the committed binding. Coordinator pause and worker binding share the existing registry fence.

Rail already reads Session families and WorkRound ownership in one SQLite snapshot. A local publication can update a row already in that snapshot or request a fresh read for a new row; it cannot add a new independent row using old ownership facts. This keeps worker and reviewer entry behind the round summary and preserves ordinary Change discussions. No schema or migration changes are needed.
