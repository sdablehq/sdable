# Scenario coverage

| Requirement / Scenario | Evidence |
| --- | --- |
| Shared error presentation exposes basic identity before expansion / Structured failure appears in multiple surfaces | Adjacent ErrorProjection browser suite (embedded, constrained Board and actual Toast); existing error-projection contract |
| A failed step projects its execution failure | Existing error-projection contract (executionFailure producer); legacy dialog browser check blocked before component render |
| Text-only error has no supplied code | Adjacent ErrorProjection browser suite and error-projection contract |
| Compact and expanded feedback share the same report | Adjacent ErrorProjection browser suite: toast and embedded disclosure, layout, copy and dismissal |
| Unknown source and outcome remain explicit | Adjacent ErrorProjection browser suite: text-only and unconfirmed report |
| Every error surface exposes diagnostic copying / Clipboard fails and user retries | Adjacent ErrorProjection browser suite: failed clipboard, selectable diagnostics, retry with identical payload |

Final focused execution: 7 files, 54 tests passed, including 6 adjacent browser cases. See verification.md for commands and limitations. New Scenarios remain Proposed; Current is not promoted by a commit. Real Agent/native App acceptance is not claimed by browser fixture results.
