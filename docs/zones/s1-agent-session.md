# S1 — Agent Connection, Session and Transcript

Status: active authority contract

## Purpose

Own Agent connectivity and conversation continuity without allowing a transcript
or Agent claim to mutate Project facts.

## Owns

- Agent connection configuration and health observation (`Connecting`,
  `Connected`, `Disconnected`);
- session identity, origin (`Draft Review`, `Mainline`, `Sidecar`) and routing;
- transcript/event persistence policy and unread state;
- explicit start and archive commands, plus connectivity retry for an active
  conversation;
- terminal session error and disconnected conditions.

## Does not own

- workspace mutation or peer coordination policy (`X1`);
- Draft approval (`C1`), Evidence admission (`E1`) or lifecycle Stage;
- account registration policy beyond connection credentials/configuration.

## Inputs and outputs

Session commands bind Project, Change where applicable, origin and Agent
configuration. Session events produce transcript projections and structured
proposals that must still enter their owning Zone through commands.

Opening the Chat composer creates a WebView-local Chat Draft, not a Session.
Core establishes and projects a Session only after accepting the first Human
message. A Chat Draft has no session identity, does not appear in the right or
global Session projections, can be closed without cleanup, and cannot be
archived.

## Invariants and recovery

- Conversation is scoped to the configured Agent and is not Project authority.
- Chat Draft and established Session are disjoint states; only an established
  Session is a navigation, unread or archive target.
- Disconnect hides unavailable conversation content while persisted Project
  facts remain readable.
- Restart never auto-resumes a session; Human resume creates or reactivates an
  explicit session according to adapter capability.
- Archive is idempotent, is unavailable while a turn is running, and cannot
  imply successful workspace cancellation.
- Secrets are stored through the native credential boundary, not transcripts.

## Projection obligations

Detail Chat, right Workspace and global Running/unread queue are views of the
same session facts. Disconnection says conversation is held by the Agent and
asks the Human to reconnect; it does not blank Board facts.

## Required failure tests

Invalid credentials, adapter unavailable, disconnect during stream, duplicate
event, out-of-order event, archive-during-turn rejection, restart with an active
remote session, explicit connectivity retry failure and transcript access after
disconnect.
