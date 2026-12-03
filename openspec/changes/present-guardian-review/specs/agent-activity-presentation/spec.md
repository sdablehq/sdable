## ADDED Requirements

### Requirement: Codex automatic reviews use a dedicated chat disclosure

Chat SHALL render an observed Codex approvalReview at its position in the activity sequence as a compact activity row with a shield icon from the shared icon library. The review SHALL remain separate from ordinary tool activity and use their normal inter-row spacing and disclosure pattern. The same presentation SHALL apply to live and restored Parts.

#### Scenario: Read an automatic review in the chat stream

- **WHEN** an observed approvalReview is displayed alongside prose or other activities
- **THEN** Chat SHALL show the shield, localized review title and native outcome when known, without a duplicate connector title or excess vertical padding
- **AND** subsequent updates of the same Part SHALL retain the row identity and any existing disclosure choice; an unknown tool name alone SHALL NOT select this presentation

#### Scenario: Inspect the native review decision

- **WHEN** Human opens an automatic review from the chat stream
- **THEN** Chat SHALL show the reported rationale, if available, with compact spacing above the shared activity details
- **AND** the existing diagnostic and raw details SHALL remain accessible; absence of optional fields SHALL NOT invent a rationale or successful outcome
- **AND** denied, timed out, and aborted decisions SHALL remain distinct and SHALL NOT present an unverified retry or approval action

#### Scenario: Preserve Codex reviews on the managed ACP connection

- **WHEN** the managed Codex connection observes a native automatic review notification and the matching ACP tool report omits the native verdict envelope
- **THEN** the bridge SHALL retain the observed review event on the matching report for the same Provider Session and review ID, including a null target item if the review has no separate tool target
- **AND** Host SHALL apply the existing approvalReview classification and preserve the observed status, rationale and original action without interpreting the title or verdict prose
- **AND** the bridge SHALL NOT create a review row for an unmatched native notification, and an ACP report without matching native evidence or a valid structured event SHALL retain its original handling
