# Native Preview Agent indicator

## Why
Human needs to see which native Preview window an Agent currently controls. Existing Host-owned Preview sessions already own binding, leases, driver lifetime and release, but the controlled native window does not project that connection.

## What Changes
- Add one external native icon at the upper-right of the exact observed Preview window after the first successful connection observation.
- Keep the icon throughout a valid connection, including observation and waiting. Derive visibility from bounded native window observations; hide the projection when observed minimized, hidden or occluded, and keep it hidden when visibility is unknown.
- Show a popover with the actual SDable icon and `Agent 正在操作`, followed by `change: <actual Change name>` derived by Host.
- Let existing NativeSessions own the helper process and cleanup. Missing projection capability fails closed; no second connection lifecycle, persisted status, target-source injection or title-bar changes are introduced.
- Restore the existing Service Bundle forwarding path if its action admission rejects supported native control operations; retain native Cua schemas and authorization boundaries.

## Impact
Affected Current: `preview-runtime`, especially fixed Preview control sessions, Host-owned Cua, scoped native capabilities and managed window identity. Relevant active changes `unify-application-visual-system`, `configure-application-appearance` and `render-service-configuration-schemas` retain their own boundaries; this proposal does not style or modify the target application's content. This is an added delta, not Current promotion. Implementation checks, isolated native observation, real Agent operation, installed release and Human Accept remain distinct evidence.
