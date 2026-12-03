# TraceCell Surface Contract

Status: active Desired surface contract; Light Figma interaction direction confirmed

## Visual direction

The product uses a restrained Linear-like workbench style with Geist typography
and one consistent Reicon icon family. Aceternity is used only as a reference
for the light canvas and folded Terminal execution-flow treatment; its marketing
visual language is not copied into the product.

The workspace is information-dense but quiet. Semantic Stage color belongs to
the Stage track and related session marker, not to the whole Card surface.

## Layer model

The horizontal shell is:

`Navigation | Main workspace | Chat session rail`

The middle column is one primary workspace with three explicit views:

- Board is the Change index and observation surface;
- Detail is the selected Change's governed fact surface;
- Chat is the selected Session or local Chat Draft surface.

Detail and Chat are not Drawers, overlays or simultaneous panes. They replace
Board in the middle column while Navigation and the Chat session rail remain
fixed. One `board | detail | chat` view state owns this projection; Change and
Session selection remain independent context. Returning to Board preserves the
Detail reading position, selected Session, transcript and unsent Chat Draft.

## Navigation

Navigation is compact and not card-shaped.

- top: Sdable icon and name;
- primary destination: Changes;
- Project Behavior children: Specs and Principles;
- bottom: Settings.

Every main destination uses the same active navigation geometry. Main and Chat
rail fill the available height without top or bottom gaps. The square-cornered
Chat rail stays separate from a borderless Main whose only outer rounding is at
the top-left and bottom-left. The selected navigation row uses the same left
radius, a square right edge and no intervening nav divider, so it joins Main as
one surface. Main and its selected navigation row are white while the remaining
navigation stays gray. Changes alone reuses one viewport-aligned dot-grid across
the selected row and its Main canvas. Hover never recolors the selected row.

Settings replaces the Main workspace content without rewriting its selected
Change, Session or view state. Its Settings SessionSpace rail remains visible;
the section list inside Settings is a quieter secondary navigation.

## Project entry

The product starts with a SourceTree-like Project Library, not an empty Board or
one-time path form. The Library is the complete initial native window, not a
narrow panel centered inside a wide application canvas. Its header contains the
Sdable icon and name on the left and the governed-Project count on the right.
Its product content has three responsibilities: one circular `Add Project`
control, selecting one known local Project, and removing Sdable management from
a known Project. Removal is revealed by a bounded left swipe on that Project
row, with Arrow Left/Right and Escape equivalents; only one row may remain open.
It does not expose a second horizontal Add button, helper copy, Settings, About,
Changes, Chat or an empty Board beside the list. Selecting a Project leaves the
Library, expands the native window and enters that Project's dedicated Board.
The Board provides an explicit route back to Projects.

`Add project…` invokes the operating system folder picker. The product does not
redraw or imitate the native picker. When the picker returns a directory,
selection opens the Sdable management confirmation. Confirmation explains that
management is removable without source loss, initializes the project control
framework and initializes Git when needed. No app account or sign-in gate
precedes the Project Library.

The removal action opens a destructive confirmation naming the Project and its
source path. Removal affects Sdable registration and owned control data only;
it never deletes project
source.

## Board and canvas

The Board view has a subtle dot-grid/canvas background. Its header is one restrained row: `Changes` on the left and
`Create Change` on the right.

Draft, Running and Ready are full columns. Done and Cancelled are vertically
folded into a narrower Terminal column with a quiet execution-flow rail. Column
headers sit directly on their track; they are not independent white cards.

Terminal has more breathing room from Ready than the ordinary Stage-to-Stage
gap and uses a quiet full-height divider. Its header and Done/Cancelled groups
begin at the same top rhythm as the active columns; the fold must not create a
large empty region above its content.

Each Stage has a stable semantic color:

- Draft: blue-gray;
- Running: orange;
- Ready: violet;
- Done: green;
- Cancelled: red.

Color is expressed by the Stage track, progress marker and session origin dot.
Change tag color is independent: clicking the Change dot cycles through a fixed
palette without opening a picker.

Scrollable regions expose non-textual continuation cues such as clipped next
content, edge fade or scrollbar affordance. Explanatory “scroll for more” copy
is not used.

## Card anatomy

A Card is a vertical flex container with a stable operation row at the bottom.
Its restrained content order is:

1. title;
2. entered-Stage time and duration on one row;
3. Requirement summary;
4. session count, including a spinning activity icon when a session is running;
5. operations.

Draft, Ready, Done and Cancelled do not display partial Requirement fractions:
they show no Requirements or an all-passed/all-accepted summary. Partial `x / y`
progress belongs to Running.

Clicking the Card body opens the Change's Detail workspace. Stage-legal operations are real buttons on
the Card:

- Draft, Running and Ready: `Delete` secondary with explicit confirmation;
- Cancelled: `Remove` secondary with permanent-removal confirmation;
- Done: no Delete or Remove;
- Draft: `Review` or `Approve & Run`;
- Running: `Stop`; borderless `Stop All` secondary;
- Await Run: `Run` and the shared `Delete`;
- Ready: `Accept`; borderless `Rework` secondary;
- Done: lightweight `Open`;
- Cancelled: lightweight `Open`; borderless `Return to Draft`.

Secondary operations sit close to the primary action and never receive a
competing outlined button treatment.

## Create Change and Draft editing

Create Change is not a modal. It opens a prospective Change workspace over the
prospective Draft editor.

The editor is structurally identical to Draft Edit so creation does not introduce
a disposable form model. Before persistence it shows neither lifecycle progress
nor Stage history. The global entry contains a multi-Spec selector; the Spec-local
entry shows one fixed Spec.

Draft exposes a destination-branch selector. The selected branch is frozen with
the contract by Approve & Run. The selector displays tracked modifications,
untracked files and conflicts with a dirty marker. Approval requires a clean
source checkout and allocates a clean isolated worktree. Dirty source material
is never silently attached. Accept performs a fresh safe-integration preflight.

Draft has read-only and editing presentations. Editing includes explicit Save or
Create Draft and Discard controls. Before Definition, Draft displays the
human-readable Contract and no Requirement instances. After validated OpenSpec
materialization, Requirements appear as compact Change-owned rows with the
operation and source Spec first and content second.

## Detail Workspace

Detail is a full middle-column Stage Book, not a Stage summary followed by a separate
content panel. The fixed header owns the Change title, Board return, Detail/Chat
view switch and global identity. Its secondary line is `Stage | Detail` in Detail
and `Stage | Session title` in a Change-owned Chat; a Project or Behavior Session
without a Change uses its own title as the primary identity. Long Session titles
are visually truncated without changing the persisted title. The Book consumes the remaining workspace without repeating outer,
Deck and Card gutters.

The Book keeps two view models:

- Current permanently selects the authoritative current Stage;
- History permits explicit selection only from authoritative visited-Stage
  snapshots and never changes the Change's actual Stage;
- History remains disabled until Q1 supplies those snapshots and entered/duration
  timestamps; the frontend never infers them from the current Stage.

The primary workflow is one ordered Z-axis group: Draft, Running, Ready and
Done. Cancelled is a separate lateral terminal branch, not the fifth step after
Done. The Stage process lives inside the Book chrome and is the accessible node
navigation for the same objects shown in the Deck.

Only the front Stage Page owns stateful content, scrolling, forms and actions.
Rear Cards retain Stage identity and depth edges but mount no compact duplicate
of the Page. The front Page uses one continuous scroll surface. Stable bookmark
tabs navigate to Summary, Definition, Requirements, Principles, Work, Evidence
and Decision anchors; they do not unmount or replace sections. Narrow layouts
move those bookmarks into a horizontal index without changing their meaning.

Current and selected history are distinct. In History, selected identifies the
front reading Page while a persistent textual/border Current marker identifies
Core authority. Background authority changes update the marker without rotating
the Deck, changing selection or stealing scroll/focus.

Stage-specific content:

- Draft: confirmed Contract, projected Requirements and Principles; read-only
  and edit modes;
- Running: Attempt/workspace, Requirements, Evidence and runtime facts;
- Ready: Candidate, Requirements and Evidence attached to every Evidence-bearing
  Requirement, plus a distinct pending Human Accept decision row;
- Done: frozen contract, Requirements, Evidence and acceptance/integration facts;
- Cancelled: retained Contract, Requirements and Common plan without execution records.

Detail never embeds a Mainline transcript, message snapshot or composer. It may
show session count/runtime status and one explicit `Open in Chat Space` route.
All conversation reading and writing happens in the Chat Workspace. Evidence,
Candidate and receipts remain in Detail because they are independently admitted
product facts rather than duplicated Chat content.

## Chat Workspace

The Chat UI uses assistant-ui components rather than a custom message system.
Figma fixes Chat placement, hierarchy and surrounding shell only. Concrete
thread, message, composer, streaming and tool-call presentation follows the
current assistant-ui primitives and adapters during implementation. Figma
sample messages are illustrative, not a second component contract. TraceCell
adapters/Core still own durable session binding, lifecycle, receipts and
Project facts.

The fixed right rail always remains visible. Without a selected Change it is the
global work queue. With a selected Change it shows that Change's sessions.

New Session affordance:

- without a selected Change: drag-only targeting;
- with a selected Change: click creates an empty Chat in that Change, while drag
  retargets before creation;
- the empty Chat asks, in Codex style, what the user wants to do in the selected
  context.

The current construction slice exposes this affordance from the Project session
rail. It records Project/selected-Change scope and creates a persisted
provider-neutral conversation. Agent availability is checked when a turn is
actually sent; app restart does not manufacture a reconnect step.

Selecting a session opens Chat as the primary middle-column workspace. The
session rail does not move or shrink. The separation between rail and Chat view
is structural; lines and headers do not span both regions.

The right rail lists every non-terminal Change as a stable group. Done retains
Session history outside the active rail. Delete clears all Sessions before
Cancelled; only the plan remains readable. Every Session under a non-terminal,
focused Change remains in the rail even when its latest turn is stopped and read.
Running activity is shown with a spinner; a completed unread Session has one dot,
without projecting an event count. Each visible Change shows five session titles
by default and can be expanded. Change groups and sessions
within a group are independently reorderable. Selecting a Change highlights its
existing group instead of replacing the rail; selecting a session opens the
same conversation in Chat.

The conversation title is the primary label. Mainline appears only as a compact
marker on its session. A separate Stage marker identifies the immutable Stage
captured when the Session was created; it does not change as the Change moves.
Returning to Board leaves the Chat title, transcript and unsent Draft in place.
A runtime Agent failure is shown inline without replacing the stored transcript
or requiring the Human to reconnect.

Reasoning and Agent activity are low-priority inline disclosures inside the
conversation flow, not peer message Cards. Streaming reasoning stays expanded,
keeps the newest content in view, and collapses when the part completes; the
Human may still toggle either state. Consecutive tool calls are projected as
one ordered activity disclosure with a compact summary such as files read,
commands run or web searched. Running activity starts expanded and completed
activity starts collapsed, while expansion reveals the individual calls and
their details. Plans, operation receipts and answer text remain outside this
grouping so protocol order and product authority are unchanged.

## Dialog patterns

### Confirmation

The generic confirmation dialog contains:

- title: `Confirm`;
- body: `Are you sure you want to perform the 'xx' action?`;
- close icon;
- Cancel and Confirm buttons.

It has no warning inset, internal border or divider. Every Card mutation routes
through this pattern.

### Agent Chat

Change Chat has one reading and writing surface: the Chat Workspace. Its header
contains New Session, Archive conversation, and Collapse. Archive remains
visible but disabled while the selected conversation has a running turn. An
archived conversation leaves the session list; restore is not currently
exposed.
Detail and other facts may route to that Workspace but never mount a second
transcript, message snapshot, composer or Agent Chat dialog.

### Vertical progress

Vertical progress dialogs do not expose an operation selector or repeat the
operation name. They contain a generic progress heading and a connected vertical
step track. Completed markers fill in sequence with motion until the final step
is filled.

There is no action area while work is running. The dialog closes automatically
after success. Failure exposes a Close button and retains the failed step.
Accept integration failure additionally exposes `Rework`, returning the Change
to Running. A dirty destination preflight preserves Ready and compares the
checkout with the frozen destination head, asking the Human to resolve any
unclassified changes before retrying; Sdable never stashes, discards or rewrites
those changes silently.

The pattern is used for approval, Stop All, Run, Accept, Delete, Remove, Return to Draft,
Rework recovery and other recoverable multi-step effects.

## Evidence and terminal content

Terminal/code Evidence uses a shell-like Aceternity-inspired treatment: restrained
dark or neutral surface, monospace content, command/output hierarchy and compact
status. It must not look like a generic white text card.

Text Evidence is inline. One compact code observation may also be inline. Multiple
code blocks or images use a counted Evidence dialog. Images support click-to-zoom
and a visible expand icon. The product does not introduce a separate Attachment
object or label.

## Settings and Guide

Settings uses lightweight sections, not one heavy card per setting.

- General and Appearance: language, theme and local display preferences;
- Agent Connections: connection cards followed by a separate routing section;
- About Sdable: installed application version, update actions and local application details.

Agent Connections presents Claude Code, Codex, OpenCode and Cursor as
conversational integrations, followed by disabled DeepSeek and Pi tabs marked
pending support. The latter remain configuration-only; their tabs offer no
configuration, Test, Connect, Routing or Conversation Session actions.

The Host definition owns runtime and authentication choices. Codex offers CLI
and App runtimes; the other conversational Agents use their declared CLI.
Codex and Claude Code may select account authentication or a Keychain-backed
API key without silent fallback. Removing a key leaves API-key authentication
selected but incomplete. Cursor uses account authentication. OpenCode owns its
provider credentials; Settings uses public probes rather than private
credential files. Failed inspection is unknown, not confirmed signed out.

Codex and Claude Code use managed official ACP connectors; Cursor and OpenCode
use native `acp` entrypoints. DeepSeek and Pi have no conversation protocol
enabled by the current Sdable integration. Installing a CLI or adding credentials
does not make those registered configuration-only integrations chat-capable.
The evaluated provider-specific limits are recorded in
[macOS runtime verification](macos-runtime-reliability-verification.md).

Configuration tests independently report Runtime, Authentication, Connector
and Protocol. `Connected` requires initialized ACP and a live Host connection;
configuration and model discovery alone cannot establish it. Provider, quota,
network and turn failures stay attached to the operation that observed them.
Routing and Composer share current-run model capabilities with loading/failure
and retry. Only advertised dimensions are shown; each admitted Turn snapshots
its input selection. Incomplete adapters are excluded from routing.

Before registration, the management confirmation projects a read-only intake
plan for `.sdable`, Git and OpenSpec. Missing foundations use green additive
rows; existing foundations are explicitly preserved. Empty folders are valid.

FirstGuide begins only after entering a Project. It is a real four-step setup
surface: select a supported process-local Node runtime, connect at least one
preferred Agent, optionally configure project Services, then review readiness.
Node and Agent steps cannot be skipped; Service may be deferred. The Agent,
Service and Node editors are the same component instances used by Settings.
Only successful completion writes the application-scoped
`setupGuideCompleted` preference. Agent or Service changes never clear it, so
another Project does not replay the guide after completion. About exposes a
manual replay entry.

Settings shows OpenSpec as a separate read-only built-in version group and Node
as selectable version/path cells. Node candidates are re-probed for each
observation, while the selection and the last machine observation are persisted
with the app so a launch opens with the previous reading and re-observes behind
it; the observation never authorizes a connection, and it is dropped when the
configuration or the selected Node no longer match. Service owns its own
runtime/readiness scope.

## Motion and accessibility

There is no Card-to-Detail morph. Board, Detail and Chat use a restrained
workspace-view transition without directional Drawer travel.
Within Detail, lifecycle progress uses X while observation/focus uses Z. Current
gathers the four primary Card shells behind the authoritative Page; History
spreads the same stable identities and moves an explicitly selected snapshot to
the front. Cancelled remains a lateral branch. There is no idle floating,
roulette, independent per-Card timer or decorative shuffle.

Every motion must have a reduced-motion equivalent. Semantic status cannot rely
on color alone; label, icon or structural position must remain available.

Reduced motion removes non-essential spatial travel and replaces it with
instant or short cross-fade state changes. Reduced transparency replaces
translucent layers and blur with opaque semantic surfaces of equivalent
contrast. These are implementation annotations, not separate workflow screens.

Long titles and unbounded source content use one-line or multi-line ellipsis as
appropriate. Content required for a decision must also provide an explicit
expand/view-full path; truncation cannot hide acceptance-critical facts.

The Light surface is confirmed first. Dark is a separate Figma page created by
token substitution after the Light interaction model is confirmed. Exhaustive
narrow-window and keyboard-focus matrices are deferred from the current
prototype, but remain implementation acceptance requirements.

Figma demonstrates motion intent but does not freeze timing or easing. Workspace,
dialog, Stage and Board transitions receive final Human confirmation in the
running desktop application, including their reduced-motion equivalents.
