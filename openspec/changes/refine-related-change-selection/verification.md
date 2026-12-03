# Verification: related Change selection

Date: 2026-10-07. Proposed behavior remains separate from Current.

## Implementation boundary

- Shared field copy is “关联 Change” / “Related Changes”; the empty read-only projection is “暂无” / “None”. The descriptive locale key, both rendered usages and its unused style were removed.
- Existing ChangeContextChoices owns the 320px-or-half-viewport candidate scroll region. Manual pagination remains outside it and can reach all non-Cancelled candidates without eagerly loading history. The five-selection guard remains separate from candidate paging.
- Authority applies the optional excluded Stage before count, ordering and limit. Existing cursor scope/count identity already includes the complete query; the frontend in-flight identity now includes exclusion too. Related candidates include Done and exclude self locally.
- Existing selected-name reads, parent edit/save/cancel callbacks, failure/retry and cursor recovery are reused. No persisted format, lifecycle, Session or Agent behavior changed.

## Executed checks

| Check | Result |
| --- | --- |
| `node apps/desktop/.runtime/openspec/package/bin/openspec.js validate refine-related-change-selection --strict` | Passed |
| `validateDefinitions(loadCatalog().catalog)` and Current `buildCoverageMatrix` inspection | No diagnostics; inherited exclusion, bounded-query, cross-page and retry Scenarios retain Catalog bindings |
| `cargo test -p sdable-core authority::repository::range_query::tests --lib -- --nocapture` | 8 passed; 1 existing ignored production-size measurement; real Authority filtering, full traversal, mismatched cursor, numbered-query rejection, cancellation expiry and refresh |
| `node --test apps/desktop/src/actions/changeQueryRequests.test.ts quality/cases/contracts/board-time-query.test.ts` | 3 passed; filtered/unfiltered requests stay separate, equal requests coalesce, failure can retry |
| `quality/node_modules/.bin/playwright test --config .test-results/playwright/chrome.config.ts quality/cases/preview/related-change-selection.spec.ts --workers 1` | 5 passed; bilingual empty state, >50 eligible records, scroll reachability, five-selection cap, deselect/reselect across pages, retry and narrow creation view |
| `node quality/checks/check-source-size.ts` | Passed; touched behavior owners remain below the restructuring trigger |
| `git diff --check` | Passed |
| `node quality/run-test-plan.ts frontend-build --workers 1 --no-report` | After the authorized dependency repair: strict TypeScript checks (13 projects, 742 maintained sources), Vite production build (3204 modules) and quality artifact boundary pass; final chunk gate fails at 510.44 kB against 500 kB |

The initial browser run exposed a fixture that used get_change_summary instead of the production get_change_projection command. It was corrected, then all five cases passed. The initial Catalog build also caught one new fixture tuple typing error; that was corrected. The earlier Catalog run then retained only the nine type diagnostics documented below; the later authorized repair eliminates them under the original compiler configuration.

## Historical type-check blocker

Earlier Catalog run: `.test-results/runs/2026-10-07T06-18-26-932Z-c0608483`, with authoritative summary and raw frontend-build-01 logs. The preceding run `.test-results/runs/2026-10-07T06-15-36-854Z-6a4e1b3e` retains the initial test tuple diagnostic as well.

That earlier failure contains nine TS7006/TS7031 implicit-any diagnostics in three untouched owners:

- `apps/desktop/src/components/assistant-ui/ModelSelector.tsx:180`: selectedValue.
- `apps/desktop/src/components/ui/Pagination.tsx:14-18`: count, destructured size/onSizeChange/options/sizeDisabled/label, and option.
- `apps/desktop/src/features/chat/AssistantComposer.tsx:110`: event.

Git diff for these three files remains empty. The same nine failures were already recorded by the concurrent retain-runtime-configuration-visibility work before this implementation. The original failure records above are retained; the user subsequently authorized diagnosis and the dependency repair below.

## Authorized type-dependency repair

The workspace split moved the React type dependency into the desktop package. The declaration files of cmdk 1.1.1, @rc-component/pagination 1.5.0 and react-textarea-autosize 8.5.9 imported React without declaring its type peer, so TypeScript followed pnpm's physical package paths to untyped React JavaScript. Module-resolution tracing and a temporary resolution-only comparison confirmed the common cause. skipLibCheck hid the declaration-file diagnostics, while application callbacks reported the nine implicit-any errors.

The existing pnpm-workspace.yaml now supplies @types/react peer dependencies for exactly these three versions, following [pnpm's TypeScript guidance](https://pnpm.io/typescript) and [packageExtensions contract](https://pnpm.io/settings/dependency-resolution#packageextensions). The lockfile records each edge to the existing @types/react 19.2.18. No package versions, compiler options or application callback annotations changed. This is engineering-policy repair under release-verification / Release 验证将行为绑定到执行 / 工程检查没有产品 Scenario, consistent with tighten-typescript-boundaries and reorganize-delivery-workspaces; it creates no product Scenario.

- The first ordinary offline install reported Already up to date without updating the graph. `pnpm install --offline --no-frozen-lockfile --no-optimistic-repeat-install` applied the metadata and lockfile changes successfully using pnpm 11.5.0, with no downloads.
- All three packages now resolve @types/react to the same installed 19.2.18 package.
- `pnpm install --offline --frozen-lockfile --no-optimistic-repeat-install` passed without rewriting the lockfile, confirming the frozen installation path.
- Catalog run `.test-results/runs/2026-10-07T07-02-09-191Z-a1fb5e5e` passed pnpm build, including strict typechecking and Vite production build, and passed the quality artifact boundary. Original compiler settings remain in force.
- Browser verification reran the same five cases with `--output .test-results/playwright/related-change-selection-after-type-fix`: 5 passed.

Installation still warns that the unbuilt workspace Connector bin at connectors/codex/dist/index.js is absent; the resolving install also emits a peer-dependency warning. These warnings did not block the frozen install, typecheck or frontend build and are recorded without extending this repair.

## Retained Catalog failure deferred by the user

The final step in run `.test-results/runs/2026-10-07T07-02-09-191Z-a1fb5e5e`, `node quality/checks/check-bundle-chunks.ts`, reports `desktop-CopZSvQs.js is 510.44 kB; maximum is 500 kB`. The run is failed overall: two process steps passed, one failed. Raw evidence is in its summary.json and stdout/stderr/frontend-build-01 through frontend-build-03 logs.

The chunk-size failure was newly exposed after the type repair allowed the build to run. Its root cause and attribution have not been established. The chunk gate and bundler configuration are unchanged. After reviewing the successful feature checks and this retained failure, the user explicitly deferred the chunk issue and subsequently requested a commit on init. That direct instruction authorizes recording the current task changes despite the known Catalog failure; it does not authorize changing the gate, claim the full Catalog passed, or establish release readiness.

The Core run also reports existing unused-import/unused-mut warnings in project_layout_v8; they do not fail this check and were left untouched.

## Evidence limits and ownership

Browser tests bundle production selection/name components, ChangeDefinitionSection and CreateChangeDrawer with simulated Host IPC and the relevant production app/selector styles. The fixture supplies parent edit/save/cancel state; it does not execute ProjectEntry or a real Core save. ProjectEntry's integration and description removal were reviewed as source. A browser screenshot confirms the candidate region's bounded layout in this fixture, not an installed native window.

No SDable Agent connector is available in this session. No real-Agent run, installed App replacement, native acceptance, Definition confirmation, Ready, Human Accept, Current promotion or release is claimed.

Concurrent runtime-configuration, history-presentation and other work remain outside this task. The commit includes only this task's related-Change changes, tests, Proposed Spec and verification records, plus the separately authorized dependency repair.
