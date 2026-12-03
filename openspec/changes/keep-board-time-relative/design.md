# Design and bounded diagnosis

| Symptom / trigger | Evidence and cause | Owner and affected paths |
| --- | --- | --- |
| Draft created after initial Board query disappears from filtered view | boardTimePreset materializes now into an end string; useBoardTimeFilter stores it for the ProjectBoard lifetime; useChangeQueryPage refreshes the same bounds on projection changes | Board time selection; Board and Cancelled |
| Return from detail or another workspace still uses old dates | ProjectBoard retains its selection while BoardStagePage unmounts and remounts | Selection is intent; mounted query owns resolution |
| New facts within the current second are omitted | localDateTime drops milliseconds and Core uses an exclusive upper bound | Resolve relative bounds numerically with millisecond precision; now maps to now + 1 ms |
| Reapplying the same filter can clear stale data on failure | A regression demonstrated that remounting Board discards the owned page; explicit refresh now enters the same query owner via a refresh revision | Query owner retains logical-filter results, while numeric windows and cursors refresh |
| Failed refresh from a history page can lose the last visible results or reuse an obsolete cursor | Regression exercises page two followed by a dynamic refresh failure; retain the visible page for the same logical selection and disable its cursor until a fresh read succeeds | Shared query result identity and ChangePageControls |
| Sliding bounds would invalidate every history cursor | Authority binds cursor identity to exact numeric query bounds | Freeze each resolved query window through pagination; refresh explicitly resets it |

The shared query hook already owns projection observation, request fencing, retry and cursors. Extend it with an optional Board time selection and one resolved window. Other consumers keep their existing numeric query scopes. Query results are retained by logical selection and cursor when refresh fails; requests are fenced by their actual resolved window. No new timer, global clock, storage field or backend protocol is needed.

Reuse the existing DayPicker and Base UI popovers for editing fixed dates. A relative value is displayed as a named value rather than fabricated fixed digits. Only now, start of today, seven local days ago and thirty local days ago are supported; this is not a general date-math parser.

Mature model comparison: [Grafana time controls](https://grafana.com/docs/grafana/latest/visualizations/dashboards/use-dashboards/) distinguish relative, absolute and fixed-start-to-now ranges. Reuse that distinction, while the existing Authority cursor contract requires an explicit resolved snapshot for pagination. React's [state adjustment guidance](https://react.dev/learn/you-might-not-need-an-effect#adjusting-some-state-when-a-prop-changes) supports resetting the owned query window when its identity changes before stale child effects commit.

Batch order: proposed delta; shared time model and query window; filter and Board wiring; unit and component regression; coverage and engineering commit. All files are owned by this task in its isolated checkout.
