## Implementation

- [x] Inspect Current, active changes and reusable selection components.
- [x] Replace the permission native select with the existing shared selector and remove obsolete styles.
- [x] Adapt existing Composer browser checks to preserve permission semantics.
- [x] Record the requested permission-chain diagnosis without changing runtime policy.

## Verification

- [x] Validate the OpenSpec delta and Scenario coverage.
- [x] Run strict TypeScript and affected browser checks.
- [x] Run the frontend build through the existing Catalog entry.
- [x] Inspect the final light/dark rendering and disabled choice.
- [x] Review the scoped diff for the task-only commit.

Exact commands, results, initial failures and limits are in verification.md. Current promotion and native/live Agent verification are not part of this presentation patch.

## Evidence boundary

This is an externally implemented presentation change. No Human Definition confirmation, SDable acceptance or release is inferred from its commit. Permission-chain diagnosis is read-only and does not authorize runtime-policy changes.

## 2026-10-07 能力依赖修正

- [x] 归集默认选择、选项来源与实际提交的共同原因，更新 delta 与 coverage。
- [x] 由 Host 能力派生权限选择并统一传入显示、门禁和提交。
- [x] 菜单只展示受支持项；能力缺失时保留失败关闭，不自动选择 fullAccess。
- [x] 更新并执行既有 Composer 场景验证与 OpenSpec / coverage 检查。
- [x] 通过 Catalog 执行前端构建并记录结果；类型、构建、隔离通过，既有分包门禁失败，整体未通过。原生 App / 真实 Agent 未验证。
- [x] 仅本次改动纳入工程 commit；Human 明确要求保留既有分包失败、直接提交，由另一个上下文处理该问题。工作区其他改动不纳入。
