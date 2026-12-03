# 验证记录

## 根因与修复边界

`AssistantComposer.onInputKeyDown` 同时负责 Markdown 快捷键和 Enter 发送。此前只向 Markdown 编辑函数传递 `isComposing`，发送分支也只以该标志排除 IME。对于 `compositionend` 已发生、`isComposing=false` 但仍为 `keyCode=229` 的确认回车，代码会调用 `submit()` → `AssistantThread.beginComposerSubmission()`（立即清空草稿）→ assistant-ui `composer.send()` → `onSend`。错误发生在 UI 键盘准入，早于 Host/Provider，不需要改变发送或恢复协议。

修复在共享键盘入口以 `isComposing || keyCode === 229` 放行输入法原生行为，在发送及 Markdown 编辑之前退出。没有调用 preventDefault，没有增加 composition 状态、超时或延迟；确认后的独立 Enter 仍立即走既有发送路径。

## 失败复现

修改实现前执行：

```sh
pnpm exec playwright test quality/cases/preview/composer-submission.spec.ts --grep 'IME-owned keys: WebKit confirmation' --workers 1 --output .test-results/composer-ime-red
```

两个用例均按预期失败。预期发送列表为空，实际分别收到 `{ text: "- 拼音", images: [] }` 和 `{ text: "- pinyin", images: [] }`；这证明确认回车确实跨过 runtime 触发了 `onSend`。此前先测 Tab 的同类用例也复现了 Markdown 编辑取消输入法默认行为。

## 修复后的检查

- `pnpm exec playwright test quality/cases/preview/composer-submission.spec.ts --workers 1 --output .test-results/composer-ime-green`：19/19 通过。包括 6 个新增 IME 用例、普通 Enter/按钮提交、Shift+Enter、列表缩进与 Undo、附件、接纳失败恢复、已接纳失败及新草稿保护。夹具使用实际生产 React 组件与 assistant-ui runtime，且构建生产 Vite 样式。
- 新增用例覆盖标准 `isComposing=true`、compositionstart 前的 processing 按键、compositionend 后 `isComposing=false` 的 processing 按键；每组含中文和原样拼音，确认 Enter、Shift+Enter、Tab、Shift+Tab 均不发送、不修改文本、不取消默认动作，后续独立 Enter 仅发送一次完整草稿。
- `node --test quality/cases/contracts/markdown-rendering.test.ts quality/cases/contracts/chat-governance.test.ts`：41/41 通过。
- `node --test quality/cases/contracts/test-catalog.test.ts`：11/11 通过，含 Current Scenario 双向绑定和内容指纹。
- Proposed coverage 检查：7 个场景均有映射，4 个继承场景全部保留；当前 Requirement 的列表续项、空项退出及粘贴场景内容未改。
- `node_modules/.bin/tsc -p tsconfig.app.json --noEmit --noUnusedLocals --noUnusedParameters --pretty false` 与 `tsconfig.node.json` 类型检查通过。
- `node quality/checks/check-source-size.mjs` 通过。
- `node .runtime/openspec/node_modules/@fission-ai/openspec/bin/openspec.js validate fix-composer-ime-confirmation --strict --no-interactive` 通过。
- `git diff --check` 通过。

## 证据范围

浏览器为本机 Playwright Chromium，输入法事件是合成的；发送终点是测试回调，并未调用真实 Provider。未重新打包或替换已安装 SDable，未以真实 macOS 拼音输入法完成原生验收，也未执行真实 Agent Turn。上游 WebKit 主干已修复历史顺序问题，但本任务未采集本机已安装 WebView 的真实输入法事件，不能据此认定其包含该上游修复。

原生待复验步骤：在更新后的 SDable Composer 输入拼音，以回车确认中文候选词或固定原样拼音，确认草稿保留且没有新增消息；随后独立按回车确认只发送一次。列表行中的输入法确认、普通 Shift+Enter、Tab/Shift+Tab 和中文草稿恢复同样需要核对。

本次工程 commit 不代表 Current 推广、SDable 生命周期迁移、Human Accept、合并或发布。
