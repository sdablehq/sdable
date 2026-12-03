> 后续边界：configure-services-for-next-run 已提出 Running 可编辑下一次选择；本目录历史验证只证明当时的只读行为，不能作为该后续行为通过证据。

## Why

ChangeDefinitionSection uses editDraft permission to mount the entire runtime configuration section. Running and later stages lose both editing and reading, although Current requires Definition to retain Service selection and allow configuration inspection. ChangeServiceSelector currently has no read-only input.

## What Changes

- Keep runtime configuration visible independently of editDraft capability.
- Reuse ChangeServiceSelector and the existing service catalog, readiness and selection reads. Supply a mutation callback only when Core permits draft editing.
- Preserve Draft saving, selection errors and new-Change selection behavior.
- Verify the production Definition component with simulated Host IPC across capability changes, empty selection, read failure and reopening.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- change-workspace-presentation: distinguish runtime configuration visibility from editing capability.

## Impact and ownership

Only Definition layout and its existing service selection component change. No Host command, Core lifecycle, persisted format, runtime freeze or Agent contract changes.

The bounded issue group has two parts of the same cause: the parent removes the viewer when editDraft is unavailable; the selector assumes every consumer can write. Fix both at their existing frontend ownership boundary. The principle selector already uses an absent callback to represent read-only choices.

Current “详情固定四个职责页签并保留历史决定 / 定义和运行逐项查看” and the corresponding delta in align-evidence-review-contract remain intact. This additive requirement supplies explicit visibility and capability constraints without rewriting their other behavior. Runtime Basis semantics remain owned by workspace-runtime and clarify-preview-runtime-configuration; this panel continues to display the existing Change service-selection projection.

This work is manual-governed. Browser fixtures are not native App or real-Agent evidence, and an engineering commit does not establish Definition confirmation, Ready, Human Accept or Current promotion.
