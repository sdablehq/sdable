# M1 — Git Material Identity

Status: active authority contract

## Purpose

Bind every approved Attempt and Candidate to exact Git material and manage
isolated checkouts without treating filesystem presence as authoritative state.

## Owns

- repository identity and observed refs;
- destination and managed branch bindings;
- persisted Change Workspace and Attempt bindings plus cleanup receipts;
- commit, tree and diff identity;
- open/reveal checkout operations requested through the native host.

## Does not own

- Draft semantics (`C1`), Agent collaboration (`X1`) or integration (`A1`);
- native file-manager UI (`H1`);
- automatic stash, discard or rewrite of Human dirty work.

## Inputs and outputs

Allocation consumes a frozen contract basis and destination observation, then
returns a unique managed branch/worktree binding. Observation returns explicit
head/tree/diff identities. Cleanup is a receipted command and may be retried.

The current construction slice already provides Git observation and clean
detached-worktree allocation through the native command boundary and Project
surface. Dirty source state blocks allocation before an Attempt is reserved.
Allocation records the single Change Workspace and later binds its Attempt; the
native boundary re-checks that persisted identity against Git reality after
restart without inventing a separate allocation receipt. Core also provides a no-stash managed commit and
destination fast-forward primitive for A1. Accept persists and retries cleanup
through explicit receipts; broader end-to-end recovery coverage remains gated.

## Invariants and recovery

- All managed paths remain inside the Project management root, under
  `.sdable/worktree/<workspace-id>/`, with exactly one Workspace per Change.
- `.sdable/` is a visible Sdable-owned project-control directory. Its nested
  `.gitignore` ignores only `worktree/`; the tracked project `.gitignore` and
  `.git/info/exclude` are not modified. Visible `.sdable` files are classified
  as Sdable-owned, not Human dirty.
- Candidate material is named by immutable Git identities, not by a mutable path.
- Target-branch observation reports tracked, untracked and conflict state before
  approval. Any dirty or conflicted source state blocks approval and Workspace
  allocation.
- Sdable never copies, adopts, stashes, discards or rewrites source dirty state.
- Existing Human branches/worktrees are not adopted or deleted implicitly.
- Restart reconciles Git reality with the persisted Workspace and Attempt
  bindings before reuse.

## Projection obligations

Expose branch, destination, checkout location, dirty/conflict observations and
safe recovery actions. Missing material is a typed failure, not an empty diff.

## Required failure tests

Path traversal/symlink escape, branch collision, missing ref, deleted worktree,
dirty/untracked source rejection, unexpected managed-worktree mutation, partial
allocation, restart after persisted binding, cleanup retry and attempted
deletion of a non-managed worktree.
