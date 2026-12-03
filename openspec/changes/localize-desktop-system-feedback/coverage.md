| Scenario | Executed evidence |
| --- | --- |
| Managed mode failure and retry use the selected language | `OrchestrationControls.browser.vitest.test.tsx` saves capacity through the production dialog with English selected. The first Host fixture response fails, the draft stays editable, and the second save updates the Board. |
| Progress failures and recovery use the selected language | `ActionExecutionDialog.browser.vitest.test.tsx` retries the existing Preview integration result read with the same command ID. `app-exit-progress.spec.ts` opens the production App shell with English selected, checks a localized project stop title, expands the original diagnostic and clicks Retry closing. Both use browser IPC fixtures. |
| A localized summary preserves source diagnostics | `error-projection.vitest.test.ts` checks the localized visible fallback and the original error ID, raw summary, detail and causes. `sendAdmission.vitest.test.ts` checks the model failure projection, copy contents and explicit retry. |

OpenSpec strict validation and the desktop TypeScript check passed. The repository scenario coverage matrix was generated for Current requirements. This table records coverage of the proposed scenarios. The browser runs used production UI with mocked Host IPC. Native macOS and real Agent sessions were not exercised.

Repository typecheck reports a pre-existing fixture type error in `quality/cases/preview/blocker-presentation.spec.ts:86`. The wider Host Review presentation run compiled and returned 9 passes and 1 failure. The failed fixture is missing `providerSessionId`, before the changed projection is reached. A test binary built before this change reproduces the same failure. The separate `agentInputReachability.vitest.test.ts` run reports two direct component invocations without a React context, in an existing concurrent worktree change.

| Follow-up scenario | Executed evidence |
| --- | --- |
| Domain observations separate localized guidance and source text | `AcceptanceProgressContent.vitest.test.ts` renders the English record-commit phase and retains the original explanation. `evidence-review-result.spec.ts` checks localized applicability and Preview status and reveals the original Chinese explanation on demand. All 7 Review browser cases passed. |
| English confirmation distinguishes Delete from Remove | `product-copy-policy.vitest.test.ts` verifies the title and consequence selected by the shared confirmation copy for each operation. |
| English tool actions and recorded review material are readable | The tool presentation contract checks actual activity headings in both languages. The Review browser suite verifies source preservation. Host compilation checks the localized title on both newly generated evidence-review requests. |

Desktop typecheck, Host compilation, source size and strict OpenSpec validation passed. The English Agent settings browser suite passed 12 of 14 cases. Its two failures concern Agent eligibility in a dropdown and hover color. The tool contract passed its action labels and still reports the existing reasoning disclosure expectation. Browser tests use mocked Host IPC. Native windows and live Agent delivery were not exercised.
