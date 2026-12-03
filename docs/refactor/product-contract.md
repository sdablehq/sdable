# TraceCell Product Contract

> Session 编辑模型已由 `openspec/changes/unify-session-workspace-execution/` 替代：Workspace 限定编辑范围；不再下发动态 writable 状态，也不按 Draft/Running 或消息来源选择只读模式。本文后续旧运行状态描述为历史施工记录。

Status: active Desired contract; implementation not implied

## Product statement

TraceCell is a local-first Change execution workbench. It combines OpenSpec
semantic artifacts, Git material identity, managed worktrees, Agent sessions,
Requirement-bound Evidence and explicit Human decisions without making
an Agent or the UI a second authority.

The primary product object is a Change. One Change is represented by one Cell
and one Card on the Board. A Card is a projection of the Change, not a separate
workflow object.

## Product navigation

Before entering a project's Board, the Human uses the persistent `Projects`
surface. It is both the project selector and the home for project-scoped
Changes and management actions; it is not a one-time path dialog.

`Add project…` invokes the operating system's folder picker. After the Human
selects a directory, Sdable explains that it will initialize and manage a
removable project-local control framework. The Human confirms before
initialization. If the directory is not a Git repository, Sdable initializes
Git as part of the same disclosed operation. Raw path entry is not the primary
selection mechanism.

The app opens directly into local project selection. Sdable has no app account,
sign-in gate or cloud identity prerequisite.

The Project Library keeps removal attached to each known Project. A bounded
left swipe reveals the destructive action; keyboard users can reveal and close
it with Arrow Left/Right or Escape. Removal always requires confirmation,
unregisters Sdable and removes only owned control data without deleting source
files, Git history or user-owned `.sdable` content.

## Project adoption and managed workspace

Sdable adopts the Project workflow, not the user's entire source checkout.
Non-Sdable processes may continue to edit the source checkout without Sdable
hooks, `AGENTS.md` edits or editor configuration changes. Sdable governs only
sessions and workspaces explicitly created by Sdable.

After explicit management consent, Sdable may create a visible, non-secret
`.sdable/` project-control directory with a nested `.gitignore` and isolated
one Workspace per Change under `.sdable/worktree/<workspace-id>/`. The directory remains
auditable like `openspec/`; only its volatile `worktree/` contents are hidden by
the nested ignore file. Sdable does not modify the tracked project `.gitignore`
or `.git/info/exclude` for this purpose. Visible `.sdable` files are
Sdable-owned and are not Human dirty.

OpenSpec remains the semantic authority and Git remains the source/material
authority. Existing `.beads`, `.git`, `openspec` and unrelated project files
are not overwritten or removed.

The first product surface contains:

- Changes;
- Project Behavior / Specs;
- Project Behavior / Principles;
- Settings.

Specs and Principles are separate destinations. There is no Project Behavior
overview page in the first release.

## One fact, one home

| Fact | Authority |
| --- | --- |
| Spec, proposal, design, Requirement and other semantic Markdown | OpenSpec files on the selected Git destination ref |
| Source changes, refs, commits, trees and worktree material | Git and the filesystem |
| Stage, Attempt, frozen contract, session binding, Host effect fences, Candidate, Evidence fold, Human decision and receipts | TraceCell control storage |
| Transcript and provider payload bytes | private Agent/session storage |
| Board, Detail, Chat lists and counters | rebuildable projections |
| Visual and interaction intent before implementation | confirmed Figma prototype plus this documentation |

No projection may silently become authority. No parsed Markdown database copy
may become another editable semantic source.

## Lifecycle

The durable Stages are:

1. Draft;
2. Running;
3. Ready;
4. Done;
5. Cancelled.

Done and Cancelled are folded into one Terminal column on the Board, but remain
distinct durable Stages.

Running may expose an `Await Run` condition after Mainline has been stopped.
Running activity, unread state, Agent connection and peer Session activity are
orthogonal to Stage and never create additional Board columns.

## Change creation and Draft

Opening Create Change does not immediately persist a Draft Change. It opens the
primary workspace as a prospective Draft editor using the same content model
and layout as later Draft editing.

Creation supports:

- a global entry that selects one or more Specs;
- a Spec-local entry whose Spec binding is fixed;
- title, story/proposal, Requirements and selected Principles;
- an explicit destination branch, editable in Draft and frozen by Approve & Run;
- discard before creation;
- explicit creation of the Draft.

Draft has two reviewed conditions:

- before Agent review, the primary operation is `Review`;
- after a fresh review result matches the Draft revision, the primary operation
  is `Approve & Run`.

Delete is available only in Draft, Running and Ready, with explicit confirmation.
It clears execution content and all conversations, retains the visible Contract,
Requirements and Common plan, and moves the Change to Cancelled only after
cleanup succeeds. Failure is visible and retryable. Cancelled offers Remove to
permanently remove the retained plan; Done rejects both operations.
See openspec/changes/unify-change-deletion for the governing delta.

Approve & Run performs a recoverable sequence: freeze the contract, create or
bind the clean managed worktree,
start Mainline and move the Change to Running. It is presented as progress, not
as one unobservable atomic event. A Mainline may authorize Start or Run only
after a durable Human intent has established the same Conversation that appears
in the Session rail. That intent may be a Chat message or the typed Approve &
Run/Run command itself; the latter is recorded as a Human command and must not
be fabricated as user-authored Chat prose. An eventless connection scaffold is
never execution proof.

## Running

Running owns the writable execution period.

- `Stop` gracefully stops Mainline only.
- `Stop All` stops every live Change, active Agent turn and Preview Runtime and
  blocks automatic Mainline recreation. It
  releases process-local Agent transports without archiving, deleting,
  disconnecting or reassigning any stored conversation; Session availability,
  Change binding and transcript remain durable facts. An admitted turn may
  append its interrupted or error settlement while Stop All waits for it.
- after Stop All, the Change remains Running in `Await Run` and exposes `Run`
  plus the shared `Delete` operation.
- `Run` validates the frozen basis and the identity of the already-bound
  worktree before starting Mainline again. A destination ref that advanced
  after the Attempt was bound does not block Resume; that divergence remains
  explicit and must be reconciled before Accept.

Mainline and Sidecars may work concurrently in the same managed Workspace.
The first Human turn of a newly established Change Session receives a bounded,
transcript-free snapshot of other non-archived Sessions on that Change. The
prompt tells the Agent to inspect the shared Workspace, avoid overlapping edits,
and wait and re-check when overlap is likely. This is advisory context, not an
exclusive writer grant, a cross-Session queue, or a conflict-free guarantee.

The first Apple Containerization Preview Runtime treats this peer-awareness rule
as a prompt-level Agent coordination contract. It does not claim to isolate a
user-owned Agent. One
Attempt binds the exact managed worktree to one namespaced runtime instance;
the container VM isolates the Preview workload and owns none of the Change
semantics or authority above. Its dynamically assigned loopback endpoint,
process state and logs are observations, not Candidate or Evidence facts.

## Ready

Ready presents the exact Candidate and the full Requirement/Evidence fold.

Ready exists only when every Evidence-bearing Requirement has applicable
Evidence on the exact Candidate basis. Partial satisfaction is not a partial
Ready condition: the Change remains Running until all such Requirements satisfy
this rule. Human Accept is a distinct decision row, not a missing-Evidence case.

- `Rework` opens an Agent Chat flow that prepares a successor Draft.
- `Accept` records an explicit Human decision and runs recoverable integration steps
  before moving the Change to Done.

There is no separate `Human Review` product Stage, condition, receipt or visual
result. The Human may inspect Ready for as long as needed, then choose `Accept`,
`Rework` or no action. Inspection alone changes no state. Accept is never
inferred from Agent completion, passing checks or the presence of Evidence.

## Done and Cancelled

Done has no workflow mutation. Its Card offers only the lightweight `Open`
affordance and all Detail content is read-only.

Cancelled preserves its Contract, Requirements and Common plan, not execution
records or conversations. It offers Remove with permanent-removal confirmation.
It offers `Open` plus `Return to Draft`, which creates a successor Draft rather
than reopening or overwriting the old Attempt.

## Requirements and Evidence

A Requirement has content as its visual and semantic focus. Textual Evidence is
shown directly beneath the Requirement in a restrained form.

Evidence is an array because one Requirement may have multiple observations.
Supported presentation categories are:

- text, rendered inline;
- code or terminal output, rendered inline when singular and compact;
- image, opened in a zoomable dialog;
- multiple code/image observations, opened from a counted Evidence control.

The Evidence control is disabled when all Evidence is already represented as
inline text. Evidence is always bound to the exact Requirement, Candidate basis,
observer/session, construction identity and limitations by Core-derived facts;
the Agent does not invent these identities.

Evidence applicability is projected as presence or absence on a Requirement.
There is no user-facing `stale Evidence` state. If a Candidate basis changes,
non-applicable Evidence disappears from that fold and the Change remains or
returns to Running.

Every Evidence record also carries an authoritative source classification:
`hostObservation`, `humanAdmission`, or `agentReport`. Core/Host derives the
Project, Change, Attempt, Requirement, material basis, source Operation,
content summary and integrity digest. Only Host observations and explicit Human
admissions participate in Requirement satisfaction. Agent reports remain
auditable and visible, but cannot satisfy a Requirement by themselves. Human
admission is not Human Accept and does not change Stage.

## Candidate and acceptance

Agent completion does not move a Change to Ready by assertion. Ready requires:

- an immutable Candidate identity;
- every Evidence-bearing Requirement has applicable Evidence;
- no Core condition prevents Candidate sealing or Ready formation;
- a successful Core fold over the exact Candidate basis.

A governed Project may configure zero or one Candidate gate. With no gate,
trusted exact-basis Evidence completeness remains sufficient for sealing. With
a gate, Host resolves the configured argv, runs it in the bound managed
worktree, and records start plus success, failure or interruption through the
existing `VerifyCandidate` Operation. The Agent never supplies command, cwd,
authority identity or basis. Sealing additionally requires the latest gate
result to be successful on the current material and gate-configuration bases;
later material or configuration changes retain history but make old proof
inapplicable.

Done additionally requires explicit Human Accept and successful controlled
integration. Git merge alone cannot decide Stage.

## Agent sessions and Chat

Mainline is the Change's primary working session. Side sessions may inspect,
discuss or contribute concurrently. SDable provides bounded peer activity on a
new Change Session's first Human turn but does not hard-block peer writes.

The right Chat Workspace is the sole transcript/composer projection. Detail may
show session status and route to it, but does not embed a compact Chat or message
snapshot. The rail always lists every Change as a stable group, whether or not a Change is selected. Each
group shows five sessions by default and may be expanded; Humans may reorder
Change groups and sessions within a Change without changing lifecycle truth.

Conversation title is the primary session identity in navigation. It is derived
from the first Human intent and persists across restart; provider thread
metadata may replace that title only when an adapter exposes an equivalent
durable field. Draft Review and Sidecar remain routing facts, not display
headlines. Mainline is represented only by a compact marker on its session.
Each Change-bound Session also carries the immutable Stage captured when Core
creates it. The rail renders that creation Stage as a separate marker; it does
not follow the Change's current Stage and does not replace origin or status.

Application restart does not turn stored conversations into disconnected UI.
Adapters resume provider conversation identity lazily when the Human sends the
next message. A real turn failure appears inline on that conversation at
runtime, while title and transcript remain visible and usable for a retry.

## Project Behavior, Specs and Principles

Specs are individually addressable semantic files and may each contain multiple
Requirements or other structured sections. A Change may be created directly
from one Spec or globally from multiple selected Specs.

OpenSpec defines `specs` as current truth. Specs can be created: a new behavior
area is represented by an ADDED delta in a Change and becomes a new Current
Spec when that accepted Change is promoted. OpenSpec also permits direct file
editing, but Sdable deliberately keeps promotion into managed Current Specs on
its controlled Change path. This is a governance boundary, not a claim that a
Spec cannot be created.

Principles are short Human-authored development instructions, not OpenSpec
documents. Each Principle has an explicit `global | project` scope and a
`base | optional` application. The Project Behavior surface shows Global and
current-Project entries in separate tabs and directly creates, edits, moves and
deletes them without invoking an Agent or creating a Change. Core computes the
effective Draft set as Global Base plus current-Project Base plus the Human's
selected applicable Optional keys. Only the Optional selection is stored on the
Draft; the frozen contract records the complete effective Principle basis so a
later Base addition cannot retroactively enter an already frozen Change and
later edits to a frozen entry are detected before execution or Accept.

Spec and Principle Chat use Behavior Sessions that never bind or appear beside
Change Sessions. A click creates a collection-level Session that can read every
object in that Behavior space; dragging New Session onto a specific Card
creates a Session frozen to that object's basis.
Governed Agent actions may propose or create a corresponding Change, but cannot
bypass the same prospective Draft and Human creation flow.

## Local preferences

Theme and language are local durable preferences.

- Theme: Light, Dark or System.
- Language: changes UI language and the language requested for Agent-generated
  Requirements and Evidence.

Every product-owned displayed string is carried by i18n resources. Source,
repository and database content is displayed as data and is not translated.
Changing language must switch the complete product-owned surface; a cosmetic
selector that leaves mixed-language UI is not acceptable.

## Restart, collaboration and integration recovery

After product restart, interrupted work is never resumed automatically. The
Human explicitly resumes an eligible session.

A stale Host effect fence is rejected by Core. Agent Sessions are not
automatically resumed, and their peer snapshots are rebuilt from current Session
facts when a new Session begins. A dedicated product screen is not required
unless Human action is necessary.

A dirty source checkout does not block discussion or prospective Draft editing,
but Change approval and Workspace allocation require a clean source checkout.
Before Accept integration, SDable performs the destination preflight against
the frozen destination head; any dirty or conflicting destination blocks the
operation. It never auto-stashes, discards or silently retargets the checkout.
If integration is unsafe, Ready is preserved and the Human is asked to resolve
the checkout, then retry Accept.

If integration fails after Accept, the Change is neither Current nor Done. The
progress dialog exposes `Rework`, which returns the Change to Running while
preserving receipts and still-applicable Evidence. A new Candidate requires a
new explicit Accept.
