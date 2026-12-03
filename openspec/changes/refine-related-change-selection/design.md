# Design

## Bounded issue group

| Symptom / trigger | Evidence and cause | Owner and remedy |
| --- | --- | --- |
| Few candidates when recent history contains Cancelled Changes | ChangeContextChoices queries 50 mixed-stage records, then filters Cancelled; filtered records consume page slots | Authority range query accepts an optional excluded Stage and applies it before count, ordering and limit |
| Long editor has no local scroll boundary | draft-inline-choices is an unconstrained grid | Shared selector owns a bounded, labelled candidate scroll area; existing manual page controls remain reachable |
| Verbose label and empty view | ProjectEntry and CreateChangeDrawer render contextChangesDescription | Remove both usages and the locale key; shared label and empty-name projection use the requested concise copy |

The exact user-observed five-item dataset is unavailable; there is no five-candidate truncation in the inspected source. Five applies to selectedIds. Mixed-stage paging is a confirmed cause of candidate-page underfill, and the regression uses cancelled-heavy history plus more than one eligible page.

## Reuse and boundaries

Extend ChangeListQuery with excludeStage, defaulting to absent. The existing SQL predicate owns exclusion; cursor scope comparison and count caching already bind the complete query. Numbered all-Change queries reject stage exclusion just as they reject stage inclusion. Existing Board and global-list requests remain unchanged. This is a read request, not persisted data; no storage migration is needed.

ChangeQueryRequests includes excludeStage in its in-flight identity. ChangeContextChoices requests excludeStage: Cancelled without activeOnly, so Done remains eligible. Only self is removed locally. Existing useChangeQueryPage and ChangePageControls continue to handle a bounded page, retry and expired cursors; the client does not eagerly fetch all history. This follows the repository's established indexed SQL filtering and manual cursor pagination instead of adding another loading lifecycle.

The editor's candidate region scrolls vertically when needed. Selection state remains in the existing consumer and is bounded at five; switching pages does not drop selected IDs. Existing selected-name reads and removal actions remain available. Unselected candidates are disabled at five and become available again after deselection.

## Verification

Core tests exercise mixed stages, Done inclusion, complete cursor traversal, query-scope mismatch, cursor expiry after cancellation and recovery. Browser tests execute production selector/query controls with simulated Host IPC and production styles, including >5 and >50 eligible records, scrolling, selection cap, empty names, creation reuse, failure/retry and page retention. Source tracing verifies removal of prose from Definition. Evidence limits and unrelated verification blockers are recorded without repairing them.
