## Implementation

- [x] Extend the existing Authority query and frontend request identity with optional stage exclusion.
- [x] Apply concise copy and bounded scrolling to the shared related-Change selector.
- [x] Cover filtering, browsing, five-selection cap and failure recovery with Core and browser tests.

## Verification and delivery

- [x] Run strict OpenSpec validation and inspect Scenario coverage.
- [x] Run affected implementation checks, source-size checks and Catalog frontend build; retain unrelated failures.
- [x] Review and commit the task-only diff after focused verification and the user's explicit decision to defer the recorded chunk-size failure.
- [x] Keep native App, real-Agent and Human acceptance claims outside local test evidence.

The task-only diff has been reviewed. The nine type errors were subsequently diagnosed and repaired with explicit user authorization by adding version-scoped React type peer dependencies through pnpm packageExtensions. Strict typechecking and the production build now pass. The final Catalog chunk gate still reports a 510.44 kB desktop chunk against the unchanged 500 kB limit. The user explicitly deferred that issue and then requested a commit on the current init branch. The failure remains recorded; this engineering commit does not claim the full Catalog passed, and unrelated changes are excluded.
