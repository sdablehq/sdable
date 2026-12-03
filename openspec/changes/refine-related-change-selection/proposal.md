# Refine related Change selection

## Why

Definition calls directly associated Changes “上下文 Change”, repeats explanatory prose, and has no bounded scroll area for editing candidates. Candidates are paged before the frontend removes Cancelled records, so cancelled history can consume most or all of a candidate page. The five-selection limit must not restrict the candidate population.

## What Changes

- Name the shared field “关联 Change” / “Related Changes”; show “暂无” / “None” when unselected and remove the descriptive paragraph.
- Display candidates in a bounded scroll area, preserve manual pagination across all project history, and keep at most five selected identities across pages.
- Exclude Cancelled at the existing Authority query boundary before counting and pagination; keep Done eligible and self excluded by the shared selector.
- Preserve existing reads, save/cancel callbacks, query errors, retries and cursor recovery.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- change-definition: concise related-Change presentation and independently bounded selection.
- change-board-query: stage exclusion before cursor pagination for related-Change candidates.

## Impact

The shared frontend selector, locale copy, query request identity and existing Core range query change. There is no persisted-format, lifecycle, Session-context or Agent-tool change. Existing selected references are not silently rewritten when another Change becomes Cancelled.

Current remains unchanged. This work is manual-governed; local tests do not imply native App observation, Human Definition confirmation, Ready, Accept or Current promotion. Concurrent runtime-configuration changes are outside this work.
