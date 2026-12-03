# Preserve source error occurrences and render nested failures

## Why

A source-owned error code identifies a category, not an individual failure. Re-projecting one failure currently allocates unrelated frontend diagnostic numbers, and secondary handling failures remain hidden inside raw JSON. Exit also observes the same cleanup attempt through command, event and final reconciliation paths.

## What Changes

Extend the existing scoped error envelope with an optional source-owned `errorId`. New owned failures create it once; cloning, wrapping, transport and recovery preserve it. Keep historical envelopes without an ID unchanged. Present causes and handling failures as separate expandable branches in the shared component, and combine repeated projections only when an explicit source identity proves equality. Operation-owned exit reporting retains distinct retry failures as nested handling evidence and reports unresolved cleanup against its existing resource failure.

## Impact

Current `error-reporting` remains authoritative for classification, transport, handling and presentation; this proposal extends the active `complete-structured-error-propagation` delta. `application-exit` cleanup, retry and admission behavior remain unchanged. No global handled registry, text-based grouping, new business lifecycle or inferred recovery is introduced. Existing opaque diagnostic storage slots retain their owner format and business interpretation; old diagnostic data is not rewritten or backfilled.
