# 验证记录

日期：2026-10-14。基线：`638171cba00ddb41d85682d388b876e1e5d750f3`；独立分支：`codex/fix-tauri-project-layout`。本记录区分源码、候选构建、真实材料只读检查和已安装产品，不记录 Human Accept。

## 已完成检查

| 检查 | 命令或边界 | 结果 |
| --- | --- | --- |
| Rust 邻近测试 | `CARGO_TARGET_DIR=.test-results/tauri-target CARGO_BUILD_JOBS=4 cargo test -p sdable-tauri-preview-integration` | 21/21 通过；包含原有接入测试和新增目录测试。 |
| Bundle TypeScript | `pnpm --filter @sdable/preview-tauri typecheck` | 通过。 |
| Bundle stage 构建 | `CARGO_TARGET_DIR=.test-results/tauri-target CARGO_BUILD_JOBS=4 node tooling/build/src/application-build-context.ts --env test run pnpm --filter @sdable/preview-tauri build` | 通过；实际构建 release Rust helper、Swift 辅助程序和生产模块闭包，并进行本地 ad-hoc 签名。 |
| Bundle 协议与隔离配置 | `node quality/checks/check-preview-integration.ts` | 通过；运行 staged Service 协议入口和相同 staged 目录解析/启动模块，覆盖默认与嵌套布局、接入修改后 ready、重复检查、显式选择、拒绝与恢复、诊断和源文件不变。 |
| Host 回归前置 | 先运行 `node tooling/build/src/application-build-context.ts --env test run pnpm --filter @sdable/desktop prepare:runtime`，再用同一构建上下文执行 `cargo build --manifest-path apps/desktop/host/Cargo.toml --no-default-features`；均使用上述 `CARGO_TARGET_DIR` | 通过；这是测试辅助 Host 的构建，不是安装 App。 |
| Provider 回归 | `CARGO_TARGET_DIR=.test-results/tauri-target CARGO_BUILD_JOBS=4 SDABLE_TEST_BUNDLE_WRITER_LOCK="$PWD/.test-results/tauri-target/release/bundle-writer-lock" node --test quality/cases/contracts/preview-startup.test.ts quality/cases/runtime/preview-tauri/provider-writer-lock.test.ts` | 最终组合 12/12 通过；覆盖真实 Host resource、实际子进程环境、成功、失败、停止、代次替换和恢复，WebDriver 与 Cua SDK 为 fixture。 |
| OpenSpec | `node apps/desktop/.runtime/openspec/package/bin/openspec.js validate fix-tauri-project-layout --strict --no-interactive` | 通过。 |
| Scenario coverage | 对照 delta 的四个 Scenario 检查本 Change coverage；调用 `loadCatalog`、`validateDefinitions` 和 `validateCatalog` | delta 4/4 有可执行映射；Catalog 结构诊断为空，1725 Scenarios、50 Definitions、2 Sets；`needsMaintenance: 138` 与原始工作区相同，未改写这些既有缺口。 |
| 发布归属 | `node scripts/check-release-framework.ts check`；`node scripts/check-release-framework.ts impact 638171cba00ddb41d85682d388b876e1e5d750f3` | 通过；选定发布单元仅 `preview-tauri`。共享锁文件使 validation set 包含全部五个产品，不表示五个产品均已完成发布验证。 |
| 格式与改动范围 | 对修改的 Rust 文件运行 `rustfmt --check --edition 2024 --config skip_children=true`，检查暂存 diff | Rust 格式通过；所有触及的行为源文件低于 900 行；无仓库级格式化。 |

## 实际 Attempt 的只读检查

对原报错的 `attempt:26675ed0-41c0-4d7c-a83b-f094046bb12e` 使用候选 staged helper 解析，得到应用根 `apps/desktop/host`、前端根 `apps/desktop`。隔离配置只写入本次独立临时目录，成功生成独立 identifier 与 frontend hook；源 `tauri.conf.json` 检查前后字节相同。没有执行该 Attempt 的 setup/start，没有修改其固定材料或业务状态。

同一材料的只读接入规划到达实际 `apps/desktop/host/src/sdable_preview.rs` 后，返回 `already exists with different contents`。该文件与基线一致，属于项目已有的专用接入实现；现有覆盖保护按规则拒绝替换。此项不证明接入 ready，也不证明原生启动；不属于本次目录假设根因的扩修范围。

## 保留的失败与准备过程

- `node node_modules/typescript/bin/tsc -p quality/tsconfig.node.json --noEmit --incremental false --pretty false` 仍失败：`apps/desktop/src/types/change.ts:1`、`runtime.ts:1`、`semantics.ts:1`、`session.ts:347` 的 `./checks` 导入触发 TS2835。原始工作区复跑得到相同四项错误；相关文件未修改。Bundle 自身的类型检查已通过。
- Provider 回归首次因本 worktree 没有 Host 测试二进制，11 项无法准备，写入锁测试通过。随后 Host 构建因尚未生成 `.runtime/notices` 失败；运行既有 `prepare:runtime` 后构建成功。
- 带真实目录 helper 的身份隔离用例使用原先 0.2 秒预算时，helper 返回 `Command failed`，尚未生成隔离配置。该用例保留全部隔离断言并补充实际子进程环境断言，改用 2 秒预算以留出原生 helper 启动时间；独立的 0.2 秒超时/重试用例保持不变。单项及最终组合重跑均通过。
- 发布框架首次因离线依赖缓存缺少 `clipboard-win v5.4.1` 失败；执行 `cargo fetch --locked` 后检查通过，未变更锁定版本。
- 构建仍报告未修改 Core/Host 文件的 unused/dead-code 告警，以及 Host debug 链接的 `__eh_frame section too large` 告警；构建退出码为 0，未将告警归零或扩展修复。

## 尚未证明的层级

- 已安装 Tauri Bundle 仍为 0.1.1；本次 stage 没有替换安装目录、发布远程 catalog 或改绑旧 Attempt。提交了发布意图，未手动提升版本，也未将同版本的新材料覆盖旧安装。
- 尚未执行新版 Bundle 安装后的原生 Preview、真实 Agent 调用与业务回读；本会话没有可用的 SDable Agent 连接。模拟 WebDriver/SDK、Host helper 和只读实际材料不能替代这些证据。
- 50104 的采样归属一致性校验保持不变；缺少当次采样前后的 owner 差异，具体触发变化仍未确认。
- Current 推广、Ready、Human Accept、合并与发布均未执行；本 delta 保持 Proposed。
