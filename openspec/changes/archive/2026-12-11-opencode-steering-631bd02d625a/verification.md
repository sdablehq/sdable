# Verification — 2026-12-11

## Status and boundaries

Implementation according to the approved Definition is complete for the OpenCode adapter. This Change is not promoted to Current, no Human Accept is claimed, and the native desktop GUI was not exercised end to end. Per the Human instruction, the full test catalog was not run; verification is limited to the directly affected Host checks, the OpenSpec strict validation and explicit real-Provider runs.

The fixed artifact basis is OpenCode `v2.5.1` (`opencode-darwin-arm64.zip`, SHA-256 `f24bb17c7176a9064827b5098d953583aed4df89b01432ae99abfe3e6068e5ca`, matching the release `SHA256SUMS`). Its ACP `initialize` advertises `_meta.steering = {supported: true}`. The locally installed `v2.2.5` does not advertise steering, so it is not used as capability evidence; the adapter enables Steering only from the actual connection declaration.

## Actual executions

| Execution | Result and evidence |
| --- | --- |
| OpenSpec strict | Passed: `node .runtime/sdable-tools/openspec/package/bin/openspec.js validate opencode-steering-631bd02d625a --strict` |
| Host compile and Clippy | `cargo check -p sdable-desktop --tests` passed through the application configuration input; Clippy lib result recorded below |
| OpenCode negotiation | `initialize` from the real `v2.5.1` binary returned `_meta: {"steering":{"supported":true}}` and `agentInfo: {"name":"OpenCode","version":"2.5.1"}` |
| Real OpenCode acceptance probe | Two direct ACP probe runs on `opencode/muse-ember-1.1-free`. After `_session/steering` returned `{"outcome":"injected"}`, the assistant messageId switched from the in-flight A to a new B and the steered instruction `STEER_ACCEPTED` was processed in the same `session/prompt` (`stopReason: "end_turn"`). Log: `.test-results/opencode-2.5.1/probe.log` |
| OpenCode adapter tests | `agent_runtime::providers::opencode_steering`: 9 passed, 0 failed, 1 ignored (the real-Provider case). Includes first-switch settlement, output-before-receipt, same-message completion, disconnect, cancel, later-turn isolation and missing-reference cases |
| Related Host filters | `agent_runtime::steering` 18 passed / 1 ignored; `agent_runtime::connection_capabilities` 13 passed; `agents::catalog::integration` 7 passed; `agent_runtime::session_controller::history::steering` 3 passed |
| Real Host live case | `real_opencode_settles_at_the_first_new_assistant_message` passed in 6.97 s with the real `v2.5.1` binary and model. Evidence: `.test-results/opencode-steering/real-consumption.json` |

## Real Provider observations

The live Host case ran the production ACP Host, the real steering claim and settlement, the real output hold and the native history read:

- The recorded cut contains only the in-flight message A's text part at its completed offset (256 UTF-16 units). The assistant content before release ended at fact 16 and contained no `STEER_ACCEPTED`; the switched message B was not applied.
- After settlement and release, the same Core assistant event gained `STEER_ACCEPTED` from B; the recorded cut stayed unchanged.
- Native replay order was: initial user input, assistant A (facts), the steered user instruction (once), assistant B (`STEER_ACCEPTED`). No duplicate steering input appeared.

## Scenario evidence

- **接纳后原 Turn 的助手输出切换消息.** Fixture cases keep several chunks of A and a tool call in the accepted state, then switch to B; a separate case emits B before the `injected` receipt and still records the cut before B. One claim produces one native `_session/steering` request, one input event and one anchor. The real Provider run independently confirms the same-turn messageId switch and processing of the steered body, and the native replay preserves the A → input → B order. Status: verified.
- **原 Turn 结束前只有接纳或同一段输出.** Same-message completion, transport loss and Host cancellation return an unknown result without publishing an input event or anchor; a later output route cannot confirm an earlier watch, and a watch without a reference never switches. Status: verified.

## Limitations

- The A→B inference can differ from the model's actual read time. This is the accepted product assumption in the design; there is no direct consumption receipt to compare.
- The real Provider was exercised through the production `AcpHost`, `SessionController` queue claim, settlement and native history replay, but without the native GUI window.
- Image transport is verified by the fixture request payload (`image/png` content block in `_session/steering`); a real image-steering run was not executed. The shared `Meta`-supplement requirement continues to route such inputs through the existing queue instead of the OpenCode steering path.
- The full Host and frontend catalogs were not run. Unrelated pre-existing warnings remain as observed.
