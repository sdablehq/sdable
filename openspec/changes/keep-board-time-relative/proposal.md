# Keep Board time ranges relative

## Why

Board currently converts the last-seven-days preset into fixed local date strings once. Later projection refreshes and view re-entry reuse the expired upper bound, hiding new Drafts. Formatting also truncates milliseconds. The Current behavior explicitly freezes these bounds; this delta proposes replacing that behavior.

## What Changes

Keep a small set of relative values in the UI, display now distinctly, and resolve them into explicit millisecond bounds at query refresh boundaries. Preserve fixed dates, bounded Authority queries, pagination, failure recovery, and query isolation.

## Impact

Affected capability: change-board-query. UI selection and query pagination own this change; Core timestamps, persistence and transport remain unchanged. This is external engineering work under the manual-governed product direction, not a Core lifecycle transition or Human Accept.
