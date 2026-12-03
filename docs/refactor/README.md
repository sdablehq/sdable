# TraceCell Refactor

Status: active reconstruction basis

This directory is the active, Git-tracked entry point for the TraceCell
reconstruction. It replaces chat-only decisions and historical managed
worktrees as the place from which the new version is designed and built.

The documents here define Desired behavior and construction constraints. They
do not claim that the corresponding runtime exists. A statement becomes an
implemented fact only when the relevant construction segment and its tests are
present in the active tree.

## Document map

- [`product-principles.md`](product-principles.md) — product direction,
  self-governance limits and the test for admitting new capabilities.
- [`first-party-agent-direction.md`](first-party-agent-direction.md) — deferred
  first-party Agent direction, product rationale and conditions for reassessment;
  no current implementation commitment.
- [`product-contract.md`](product-contract.md) — product vocabulary, authority,
  lifecycle, operations, Evidence, Agent sessions, Spec and Principle.
- [`surface-contract.md`](surface-contract.md) — Board, Card, Detail workspace,
  Chat Workspace, dialogs, Settings and interaction behavior.
- [`figma-prototype.md`](figma-prototype.md) — the traceable Figma file, page and
  key frame identities, coverage, review status and confirmation gate.
- [`construction-plan.md`](construction-plan.md) — ordered, independently
  verifiable construction segments and their prerequisites.
- [`user-story-coverage.md`](user-story-coverage.md) — entry-to-restart journey,
  Stage and omission-closure matrix.
- [`multi-runtime-preview-v1.md`](multi-runtime-preview-v1.md) — Target-addressed
  Runtime identity, provider and presentation seams, compatibility and acceptance.
- [`../zones/README.md`](../zones/README.md) — authority-owner and transaction
  boundary index used by the implementation plan.
- `docs/construction/` — internal non-authoritative query, native-host,
  product-surface and packaging records, not part of the public source tree.

## Authority and recovery

For the reconstruction direction, this directory and `docs/zones/` are the
active documentation authority. Historical documents under registered
`.sdable/worktree/` paths are provenance and source material only. They do not
override this directory and must not be imported wholesale. The current managed
worktree decision is `.sdable/worktree/`, with visible `.sdable/` and a nested
`.sdable/.gitignore` hiding only volatile worktree material. Historical
`.sdable/worktree/` content is not an implementation instruction for ownership,
receipts or lifecycle semantics.

The main retained historical source is:

`../../.sdable/worktree/celltrace-visual-contract-v13r1/docs/`

Its useful material was filtered into the active documents by responsibility:

| Retained subject | Historical source | Active destination |
| --- | --- | --- |
| Change lifecycle and authority | `architecture/change-transaction-model.md` | `product-contract.md` |
| Mainline, Sidecar and peer coordination | `architecture/change-chat-conversation-orchestration.md` | `product-contract.md` |
| Apple Containerization Preview Runtime v1 | `apple-containerization-preview-runtime-v1.md` | `product-contract.md`, `construction-plan.md` |
| Storage admission and projections | `architecture/change-transaction-storage-contract.md` | `product-contract.md`, Zone documents |
| Spec and Principle behavior | `architecture/project-behavior-and-principle-contract.md` | `product-contract.md`, `surface-contract.md` |
| Board, Card, Detail and motion | `architecture/change-card-interface-and-motion.md` | `surface-contract.md` |
| Requirement and Evidence display | `architecture/celltrace-verification-ready-design-note.md` | `product-contract.md`, `surface-contract.md` |

Later decisions made during the SDable Figma review take precedence over a
conflicting historical visual suggestion when they are explicitly recorded in
`surface-contract.md` or `figma-prototype.md`.

## Large-contract decomposition

The two large contracts remain the readable product/interaction authority. The
documents below split their execution responsibility without copying that prose
into competing sources of truth:

| Contract subject | Execution owner |
| --- | --- |
| Project entry, registry, removable management, local preference | Z00; H1 supplies native capabilities |
| Identity, Stage, command CAS, fence and receipts | K0 |
| Draft, Specs, Principles, Requirements and approval | C1 |
| Branch, worktree, commit/tree/diff and cleanup | M1 |
| Agent connection, Chat, transcript, unread and explicit resume | S1 |
| Mainline/Sidecar peer awareness, Stop and effect recovery | X1 |
| Evidence payload, binding, applicability and retention | E1 |
| Candidate completeness and immutable seal | P1 |
| Deterministic Ready formation | R1 |
| Ready invalidation and Rework | W1 |
| Human Accept, OpenSpec/Git integration and terminal closeout | A1 |
| Board/Detail/Chat joined reads | Q1 |
| Folder picker, file manager, process and credential boundary | H1 |
| Interactions, i18n, Guide, Light/Dark and accessibility | U1 |
| Build, desktop E2E, visual and recovery evidence | T1 |

The end-to-end matrix then checks for behavior that falls between these rows.
Adding another domain Zone requires an uncovered authority or transaction
boundary; it is not justified merely by a new screen.

## Construction gate

Construction is divided into semantic/runtime segments and product-surface
segments.

- Semantic/runtime segments may proceed when their active contract and Zone
  boundary are complete and independently testable.
- Product-surface construction may not begin until the Figma prototype is
  explicitly confirmed and `figma-prototype.md` records that confirmation.
- Confirmation of the prototype freezes the reviewed interaction contract; it
  is not Human Accept of an implemented Change and does not prove runtime
  capability.
- Small implementation drift is reconciled after the first coherent version;
  the retired self-governance system is not reinstated to police construction.

## Change policy

When a product decision changes:

1. update the relevant active contract;
2. update the Figma prototype when the decision is visual or interactive;
3. record affected construction segments;
4. confirm the prototype again if a confirmed key path materially changes;
5. implement only from the resulting active basis.
