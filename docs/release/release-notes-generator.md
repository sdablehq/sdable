# 发布说明生成器

[准备发布](../../.github/workflows/release-candidate.yml)支持两种模式。默认由 Release Please 从产品提交生成英文说明，可人工补充中文。设为 `llm` 时，同一个 Ubuntu 作业生成中英文版本亮点和分类条目，App 与连接器目录都要求双语。合并后本机和云端使用同一份定稿，不再访问模型。

## 启用

1. 将代码和工作流合入 `main`。保留已有的 `RELEASE_PLEASE_TOKEN`。选择支持 [Chat Completions](https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create) 的服务及模型，确认支持 Bearer 密钥、`system` 消息和 [JSON 对象模式](https://developers.openai.com/api/docs/guides/structured-outputs/)。核对成本限额与条目外发范围。
2. 打开 [Settings → Secrets and variables → Actions](https://github.com/sdablehq/sdable/settings/secrets/actions)。在 Secrets 下使用 New repository secret，在 Variables 下使用 New repository variable。按表中顺序配置，开关最后添加。

| 位置 | 名称 | 填写内容 |
| --- | --- | --- |
| Secret | `RELEASE_NOTES_API_KEY` | 发布专用模型密钥，避免复用用户或开发 Agent 的密钥 |
| Variable | `RELEASE_NOTES_BASE_URL` | 服务商给出的 HTTPS API 根地址，例如 `https://model.example.com/v1`，示例域名需替换 |
| Variable | `RELEASE_NOTES_MODEL` | 服务商提供的准确模型 ID |
| Variable | `RELEASE_NOTES_MODE` | `llm` |

3. 在 [准备发布](https://github.com/sdablehq/sdable/actions/workflows/release-candidate.yml) 选择 Run workflow → main → app。选择存在可发布变更的时机。该操作会创建或刷新真实的候选 PR。没有新提交时不会发起模型请求。若 `main` 已有 `## Unreleased`、目标版本已定稿或候选日志已人工修订，会保留该内容。英文预写稿在双语模式下需人工补齐。
4. 在候选 PR 与产品 `CHANGELOG.md` 核对摘要、术语、分类、提交链接和升级提示。相同输入重跑应复用结果。用相同方式检查 `connector-catalog`。无须把密钥配置在本机、App 打包、合并检查或分发工作流中。
5. 在候选分支可运行以下无密钥检查。合并前确认最新一次准备成功且覆盖当前 main，分支保护可要求候选与目标分支同步。校验只检查本次 PR 事件携带的基线，不会在 main 每次变化时自动使旧结果失效。

```sh
RELEASE_NOTES_MODE=llm pnpm release:candidate verify --product app
RELEASE_NOTES_MODE=llm pnpm release:candidate verify --product connector-catalog
```

默认在推送到 main 时准备所有开放产品。手动触发限制为 main。请只允许受信任的管理员修改工作流、模型地址和密钥。仓库级 [Secrets](https://docs.github.com/en/actions/how-tos/write-workflows/choose-what-workflows-do/use-secrets) 与 [Variables](https://docs.github.com/en/actions/how-tos/write-workflows/choose-what-workflows-do/use-variables) 由维护者管理。不要把密钥写在变量、URL、提示或提交中。

## 传输与验证

- [命令入口](../../scripts/release-candidate.ts)只在显式开启时读取配置。请求将 `/chat/completions` 拼到根地址，使用 `response_format.type=json_object`，读取 `choices[0].message.content`，要求 `finish_reason=stop`。地址应包含服务需要的版本路径，省略末尾的 `/chat/completions`。不接受明文 HTTP、IP 字面量、URL 凭据、查询参数或重定向。
- [模型适配器](../../tooling/build/src/release/llm-release-notes.ts)发送产品标识、候选版本及条目的 ID、分类与正文。条目来自 Release Please 选中的提交，手动补建时来自全仓可展示的提交标题。会去除提交链接和普通网址。不会主动读取源文件、PR 全文或私有日志供模型使用。提交标题本身可能含敏感信息，启用前需确认其可外发。
- [说明生成器](../../tooling/build/src/release/release-notes.ts)检查中英文、版本号、行内代码和来源覆盖。允许同类合并，每个来源只能出现一次。只恢复原始提交链接。通过校验不代表所有事实和翻译都正确，维护者仍需审核。
- 候选提交的 `Sdable-Release-Notes-Input` 记录输入摘要。服务地址、模型、提示、产品、版本和来源相同且原译文校验通过时复用候选段落。输入变化时重做本次版本，历史版本保留。密钥轮换不影响缓存。手工定稿文件受保护，需要自行合入新增内容。

## 失败与回退

- 配置缺失、无效模式或无权限时修复仓库设置，再重新运行。每次请求超时 30 秒，连接失败、超时、HTTP 408、429 和指定的 5xx 最多尝试三次。请求上限 64,000 字节，回复上限 512,000 字节，每个文案字段上限 500 个字符。
- 返回截断、缺译、来源异常、内容不合格或请求失败时，工作流停止生成该产品的候选，不会用英文覆盖上一次成功结果。人工说明缺译或无可用条目时，按候选校验提示补齐。合并检查无需访问模型。
- 关闭时将 `RELEASE_NOTES_MODE` 改为 `conventional` 或删除该变量，重跑准备流程。自动生成的稿件将回到默认英文逻辑，人工稿保留。停用服务后可删除密钥。已合并版本的构建和重试不受开关变化影响。
