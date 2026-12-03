# Z00 — Project Registry and Bootstrap

Status: active authority contract

## Purpose

Own the local registry that decides which folders are managed as Sdable
Projects and establish the clean, removable project-control root for each
Project.

## Owns

- Project identity, display metadata and selected source-folder binding;
- add, open, switch and unregister Project commands;
- management consent and initialization receipt;
- Git initialization when the confirmed folder is not already a repository;
- SupportLib preference root for the application-scoped setup-guide completion
  fact.

## Does not own

- native folder-picker presentation (`H1`);
- Git commit/ref material after registration (`M1`);
- account identity or cloud synchronization;
- source-folder deletion when management is removed.

## Inputs and outputs

`RegisterProject` consumes a user-selected canonical folder and explicit
management consent. It returns a stable Project identity plus initialization
receipts. `UnregisterProject` removes sdable management records and Sdable-owned
project-control files only when no managed worktree material remains; user-added
control files and source files remain intact. Reads expose registered, recent and
currently selected Projects without requiring sign-in.

## Invariants and recovery

- The same canonical folder cannot be registered as two Projects.
- Initialization is restart-safe and either completes or remains recoverable;
  a partially initialized folder is never silently presented as ready.
- Existing Git history is never replaced. Missing Git may be initialized only
  after consent.
- Non-Sdable dirty source state remains untouched. Bootstrap never stashes,
  discards or silently adopts it; M1 blocks Workspace allocation until the
  source checkout is clean when a Change worktree is approved.
- A pre-manifest `.sdable/` directory is adoptable only when it is empty or
  contains exactly the reserved `worktree/` directory. Bootstrap may add its
  manifest and nested ignore in place, but never enumerates, moves or deletes
  existing worktree material. Any other entry keeps the directory in conflict
  for Human recovery.
- An unavailable folder remains a registry fact with a recoverable error; it is
  not automatically unregistered. A manual rebind updates only its source path
  when the selected folder proves the same `.sdable` ProjectId and retains Git;
  the native boundary also rebases persisted Attempt worktree paths.

## Projection obligations

Expose empty Projects, unavailable folders, registration progress, removable
management meaning, and the distinction between unregistering and deleting
source. `H1` supplies native selection/reveal effects; `U1` renders them.

## Required failure tests

Duplicate or aliased paths, permission denial, missing folder, restart during
initialization, safe worktree-only migration, rejection of unknown `.sdable`
entries, existing non-empty repository, failed Git initialization, unregister
retry, rebind identity mismatch and confirmation that source files survive
unregister.
