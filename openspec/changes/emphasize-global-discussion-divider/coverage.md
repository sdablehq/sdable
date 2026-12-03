# Scenario coverage

| Current / Proposed Scenario | 验证入口 | 范围 |
| --- | --- | --- |
| 没有可展示的 Change；同时有 Change 与总体分组 | `quality/cases/preview/project-session-rail.spec.ts`：`Changes Rail omits the empty Change area and separates groups only when both exist` | 空列表不保留分界；可见分组使用嵌入标题的横线；明暗主题及窄 Rail 截图 |
| Change 查询未完成或失败 | 同文件：`Change query failure stays visible without an empty group or divider` | 失败反馈与分组分界的显示条件 |
| 项目讨论标题仅展开或折叠分组 | 同文件：`project discussion title only toggles its Session group` | 点击、Enter、Space、分页数量及 Session 选择保持 |
| 展开后可滚动到最后一个会话；项目级会话逐批展开 | 同文件：`project sessions reveal ten at a time and the full right list scrolls` | 增加留白后仍可访问完整列表 |

## 验证记录

2026-10-04，本工作区实际执行：

- `OPENSPEC_TELEMETRY=0 node .runtime/openspec/package/bin/openspec.js validate emphasize-global-discussion-divider --type change --strict`：通过。
- 同一 CLI 校验 `workspace-navigation-presentation --type spec --strict`：通过；未推广 Current。
- 通过 `buildCoverageMatrix(testDefinitions)` 检查两个相关 Requirement 的七个 Current Scenario：均有 Catalog 映射。本次 delta 保留既有 Scenario 身份，映射本身不表示全部执行。
- `node node_modules/typescript/bin/tsc -p tsconfig.app.json --noEmit --incremental false --pretty false` 和对应 `tsconfig.tests.json`：通过。
- 使用系统缓存中已安装的同版本 Chromium 执行 `node node_modules/@playwright/test/cli.js test quality/cases/preview/project-session-rail.spec.ts --grep 'Changes Rail omits|Change query failure|project sessions reveal|project discussion title' --workers 1`：最终四项通过（5.4s）。该路径实际编译并渲染当前 Sass 与 Rail 组件。
- 实际查看 260px 明、暗主题及 200px 英文 Rail 截图。初版固定长度横线挤占英文标题，已统一改为按可用空间伸缩；最终英文标题完整可见，两侧横线和末端箭头均可辨认。
- 旧的组间 `border-top` / `padding-top` 规则已移除；无 Change 时两侧装饰均不显示；旧标题按钮和折叠状态直接复用。
- `git diff --check`：通过。

浏览器截图与原始报告保存在本地派生产物 `.test-results/global-discussion-divider/`，未纳入源码。未执行原生 App、真实 Agent / Provider 或全量发布门禁；浏览器 fixture 不代表这些验证，也不代表 Human Accept。
