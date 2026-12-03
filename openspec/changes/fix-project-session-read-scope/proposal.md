# Scope project reads to the opened workspace

## Why

Projects activate their business stores only after Host preparation. The unused global Session projection still runs when the Projects page mounts and whenever project, session, or unread state changes. It enumerates every registered Project and fails as soon as one Session store is not active. The resulting error is unrelated to the workspace the Human opened.

## What Changes

- Remove the unused global Session request, Host command, view types, derived list, and cross-project selection state.
- Keep the existing project opening sequence: prepare the selected Project, read its workspace and semantics plus visible Board first pages, then present the workspace.
- Reuse the project projection cache, in-flight request sharing, and invalidation subscriptions. Keep history pagination and Agent/Preview execution boundaries unchanged.
- Verify that the Projects list and an opened healthy Project do not read unopened Projects, and that opening, switching, session display, and retry still work.

## Capabilities

### Modified Capabilities

- `entity-read-projection`: limit interface reads to the application list or the opened Project instead of sweeping registered Project business stores.

## Impact

The change removes an internal IPC with no UI consumer. No persisted data format, Session identity, migration, Agent protocol, or runtime activation rule changes. Existing `project-management` opening requirements and the active `fix-project-opening-navigation` behavior remain in force. This external engineering fix does not represent an SDable Run, Ready, Human Accept, or release.
