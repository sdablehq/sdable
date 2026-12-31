# Git 原生行为与 Sdable 限制清理方案

2026-12-29 · 待评审 · 代码基线 `0a9b75c92` · [ADR-0002](../adr/ADR-0002-engineering-principles.md#默认沿用原生能力限制要有实际依据)

本文保留调查与对照证据。统一方案、规范差量和实施顺序见 [OpenSpec 变更 restore-native-git-behavior](../../openspec/changes/restore-native-git-behavior/proposal.md)。

**先撤销按配置判定项目不可用的规则。** 普通项目沿用现有 Git 配置，用户无需卸载 Husky、关闭签名或改全局配置。Sdable 继续决定谁能操作哪个仓库、要交付什么版本、能否覆盖或删除、哪些数据获准传输。Git 报错时先查实际效果，再决定如何继续。

本次只提出方案。范围覆盖桌面 Host 的第一方 Git 入口、工作树包、定义材料、同步与验收、LFS 本地与远端、清理恢复和随包运行时。用户终端、Agent 自行发起的命令、构建发布与测试夹具不套用 Host 策略。默认放行针对已经授权的操作，公共入口仍只接受明确的业务请求。

## 评审结论速览

| 决定 | 适用范围 | 交付判断 |
|---|---|---|
| 直接撤销 | 钩子路径、脚本白名单、驱动注册检查、include、无值配置、签名和验签预判 | 原生 Git 能完成时，Sdable 不再因发现配置而提前拒绝 |
| 先改调用再删 | 全量配置重放、部分执行参数、验收提交构造、LFS 过滤与传输接管 | 用户原有检查确实生效，失败不漏记已发生的写入，重试不重复提交 |
| 依据实测保留 | 内容缺失或错版、外部修改、未完成操作、引用已变、部分传输和回收 | 在受影响的写入或交付前停止，其他操作可继续 |
| 维持产品契约 | 授权范围、仓库和工作区归属、验收目标、凭据去向 | 只在用户授权的对象和范围内完成请求 |

## 判断依据

| 证据 | 实际观察 | 能支持的决定 |
|---|---|---|
| 内测反馈与本地对照 | 准备 OpenSpec 指令时报 90903。14 组 Host 条件中 9 组命中相同技术详情，4 组通过，1 组因默认目录的活跃钩子被另一条规则挡住。已有工作区写入仓库级 `.husky/_` 后能提交，主目录 HEAD 未变，后续准备被拒 | 删除自定义路径一律拒绝的判断。无法从反馈确定用户安装了 Husky |
| 本轮新增对照 | 仓库级 include 引入一个普通布尔项、无值布尔项、无文件匹配的 smudge 分别复现。随包 Git 成功创建工作树，Host 临时材料测试均在进入业务步骤前报 90903 | 取消全量配置重放及按驱动注册情况拒绝 |
| 真实 Git 隔离实验 | 成功的 post-checkout 执行一次。人为令它返回 1，Git 报错，工作树却已登记。相对路径脚本仅在来源目录存在时，普通检出调用一次，改到新目录补跑调用零次。仅目标提交包含脚本时结果相反 | 保留 Git 原生触发时机，失败后核对已生效步骤。不能据此禁止钩子或认定内测现场脚本失败 |
| [原 LFS 反馈](../../openspec/changes/support-git-lfs/proposal.md)与[复测](../../openspec/changes/support-git-lfs/verification.md#既有探索与证据边界) | 全局标准 LFS 注册曾让空目录接入失败。当前登记已经改为读取元数据，空目录和闲置规则回归通过 | 保留轻量登记。旧问题已修，不能据此要求所有仓库替换过滤器 |
| [LFS 实测](../../openspec/changes/support-git-lfs/verification.md#前一批运行证据)与[工作区回收实验](../../openspec/changes/reclaim-owned-resources-without-material-gates/coverage.md#L31) | 干净检出可能只剩指针。规则变化时索引可复用旧内容。引用事务钩子可在目录已删除后拒绝删除分支 | 保留真实字节、规则变化和分阶段恢复校验，缩小阻断范围 |

历史测试中，[空目录必须拒绝](../../apps/desktop/host/src/git/extensions/tests.rs#L122)、[自定义驱动即使闲置也拒绝](../../apps/desktop/host/src/git/extensions/tests.rs#L139)证明了原有策略生效。它们没有复现 Git 对 Sdable 的破坏。下文“未见案例”指本轮在仓库记录和对照中未找到支持该限制的实例。

## 一、直接撤销的准入规则

“撤销”指去掉该拒绝条件，不为某个框架、路径或脚本摘要新增例外。涉及共用执行代码时，同步落实下一节的调用改动。原生 Git 自己拒绝的配置或命令仍如实返回。

| 当前处理与位置 | 建议改动 | 依据与验收 |
|---|---|---|
| [钩子](../../apps/desktop/host/src/git/extensions.rs#L228)只认公共目录下的 hooks，检查链接、可执行位及少数 LFS 3.8.1 脚本摘要 | 删除目录相等、脚本位置、可执行即拒及摘要白名单。删掉[命中 LFS 后把整条命令的 hooksPath 改成 /dev/null](../../apps/desktop/host/src/git/execution.rs#L95)的分支 | 重跑内测矩阵。默认、自定义、链接、用户主动禁用均与同版本 Git 对照。正常钩子由 Git 调用，失败不补跑。独立验证标准 LFS 与团队钩子共存 |
| [过滤器与合并驱动](../../apps/desktop/host/src/git/extensions.rs#L394)遇到非空 clean、smudge、process 或自定义 merge driver 就拒绝相关命令 | 交给 Git 按属性、路径和操作选择，包括 required 与可选驱动。取消[同步前模拟 rebase 和 update-ref 的二次准入](../../apps/desktop/host/src/git/synchronization.rs#L260) | 闲置驱动实测误拦。匹配时对照转换后的文件和索引、合并结果、退出状态，真实冲突保留现场 |
| [签名与验签](../../apps/desktop/host/src/git/extensions.rs#L145)提前拒绝 commit.gpgSign、显式签名、merge.verifySignatures、verify-commit、verify-tag | 删除预测性拒绝。实际发出的命令遵循 Git 的签名设置，不加跳过参数。验收构造提交另见下节 | 未见配置本身导致错误材料的案例。分别验证签名可用、密钥不可用、验签拒绝。未调用的命令不算新增产品入口 |
| [配置](../../apps/desktop/host/src/git/configuration.rs#L32)拒绝仓库或工作树 include、includeIf 和不能重放的无值项 | 删除这些限制和通用配置快照重放。按实际工作树让 Git 解析配置，只读取业务需要的字段，保留原生配置错误 | 已复现 include 与无值项。增加不同分支和工作树的条件包含、多值覆盖、空值与无值、损坏配置对照 |
| [交互与继续](../../apps/desktop/host/src/git/extensions.rs#L436)自行解析 todo，按指令种类、编辑器和 exec 预测失败 | 删除第二套 todo 语法判定。仅继续已确认归属且获准继续的操作。需要用户输入时保留现场并提供原生处理入口 | 未见按指令全面拒绝的依据。已有变基和冲突不被当作新任务接管。普通同步不新增自动执行外部遗留计划的权限 |
| [调用选项解析](../../apps/desktop/host/src/git/extensions.rs#L24)为以上检查另维护一份 Git 语法 | 随依赖移除 Invocation、重复 config 查询及专用未检查入口。无须暴露任意参数。内部不偷偷加 --no-verify 或 --no-gpg-sign | 检查所有调用方，包括[执行入口](../../apps/desktop/host/src/git/execution.rs#L85)和同步。用命令构造测试保证调用与授权一致 |

## 二、改调用方式后再撤销的限制

| 范围 | 当前差异与处理 |
|---|---|
| 权限与后台操作 | [现行规范](../../openspec/specs/execution-workspace/git-operations/spec.md)要求 Host 不扩大调用者的项目代码执行权限。[LFS 变更](../../openspec/changes/support-git-lfs/specs/execution-workspace/git-operations/spec.md)还要求隔离继承程序。实施时一起修订。已获项目执行授权的操作走原生 Git。仅有读取授权时优先读提交对象、树和索引；需要实际检出并可能运行项目代码时使用已有项目执行授权流程。不可用 Host 隐式代授，也不按配置名称挡住只读请求 |
| [定义材料](../../apps/desktop/host/src/commands/change/definition/definition_materials/temporary.rs#L228) | 目前每次准备都创建临时分支和工作树。首批沿用该流程，校验基于指定提交的 OpenSpec 输入。若只读请求无法取得执行权限，优先评估从固定树导出实际所需材料，验证外部 schema、相对路径、LFS 和清理等价后再替换。不得改读用户的脏目录 |
| [验收写入](../../apps/desktop/host/src/git/accept_commit_effect.rs#L39)与[合并树提交](../../apps/desktop/host/src/git/acceptance.rs#L214) | 当前分别构造原始对象后 hash-object、update-ref，或调用 commit-tree。删除扩展检查不会自动获得 git commit 的钩子和签名行为。区分内部材料对象与最终验收提交。最终提交优先在隔离准备工作树按原生提交语义生成，核对唯一父提交或初始提交、最终树、身份、已审消息与验收标记。签名后以实际 OID 和原始字节持久化，再推进目标。崩溃后按原请求核对已生成对象，禁止盲目重签或重复提交。钩子改动已审内容时保留差异并要求复核 |
| [工作树分配](../../crates/worktree-git/src/allocation.rs#L131)与[集成](../../apps/desktop/host/src/git/integration.rs#L59) | 当前创建后发现任意脏状态即失败，命令非零会早于后置检查返回。改为先保留原始结果，再读登记、真实路径、分支、HEAD、索引及变更。区分未创建、已创建但初始化失败、材料已变化、结果未知。额外生成的文件不能被自动提交或删除，只有影响交付依据时阻止对应交付。分支已推进也不能吞掉原错误 |
| [配置环境](../../apps/desktop/host/src/git/execution.rs#L145) | 不再用 GIT_CONFIG_COUNT 把系统、全局和仓库设置重放为命令级设置。仍从应用正确定位 Git、模板与助手，清掉会把命令指向另一个仓库、索引、对象库的继承值和未授权命令注入。核对 GUI 与终端 PATH、签名工具、LFS 依赖的实际差异，不替用户修改配置 |
| [执行选项](../../apps/desktop/host/src/git/execution.rs#L164) | 未见全局关闭 fsmonitor 的必要，普通操作恢复默认。将禁用自动维护、gc、diff 索引刷新和可选锁缩到有只读或私有索引要求的命令。splitIndex=false 限私有索引。禁用分页、终端提示和非交互编辑器只服务相应调用，不能把需要交互的步骤当成已确认。120 秒默认预算和清理期限属于进程管理，超时要回读结果 |
| [差异](../../apps/desktop/host/src/git/material.rs#L156)、[历史](../../apps/desktop/host/src/git/history.rs#L76)与[材料](../../apps/desktop/host/src/git/exact_material.rs#L137) | 外部 diff、textconv、签名展示与差异环境变量不应在所有场景关闭。机器解析及原始指纹固定输出，显示用途独立处理。保留预览截断与完整摘要的区别。历史显示条数、操作元数据读取上限不作为仓库准入条件 |

## 三、LFS 按用途拆开

[随包清单](../../third-party/git/distribution.json)已有 Git 2.56.1 和 Git LFS 3.8.1。普通 Git 操作优先使用项目已有配置和原生客户端。保留用户明确使用的资源管理能力，尤其是离线取回、指定版本导出、显式传输和已保存内容的恢复。以下各项可分别交付。

| 当前限制 | 结论和替代方式 | 证据或解除条件 |
|---|---|---|
| [标准命令置空并强制 required](../../apps/desktop/host/src/git/configuration.rs#L108)，[对一批命令注入自有 process](../../apps/desktop/host/src/git/lfs/binding.rs#L4) | **撤销全局接管**。先移除无关命令上的改写，保留用户的 skip、可选与必需语义。匹配文件由原生 Git LFS 跑对照，确认可交付和离线无隐式上传下载后再删相应替代实现 | [旧实测](../../openspec/changes/support-git-lfs/verification.md#增补的阻断与恢复验证)发现 write-tree 可再次触发 clean，首次暂存也可能安装钩子。只读观察不应创造对象或改配置。确有差异时仅在该读取路径使用无写入的探测 |
| [全树预查](../../apps/desktop/host/src/git/lfs.rs#L51)用于分配、恢复、变基、合并和快进 | **按交付范围缩小**。只读指定文件按路径取，纯元数据不要求对象齐全。完整工作树交接仍核对所承诺的全部文件，快进检查保留项。缺件只暂停实际依赖步骤 | [嵌套属性测试](../../apps/desktop/host/src/git/tests/lfs.rs#L165)、[交接测试](../../apps/desktop/host/src/git/lfs/guard.rs#L22)覆盖缺件和真实材料。用无关历史缺件、当前占位和有意跳过下载分别验收 |
| [只接受默认存储、拒绝 lfs.extension.* 或强制锁](../../apps/desktop/host/src/git/lfs/binding.rs#L83) | **去掉配置存在即拒绝**。存储位置按客户端实际解析结果定位。自定义转换交回原客户端，锁只在规则适用的写入或传输中执行。共享存储不取得删除权 | 未见仅配置即冲突的证据。现有保留副本、上传回执和临时文件依赖默认目录布局，不能只删路径判断。验证绝对和相对目录、两个工作树及共享存储、既有回执仍可读。强制锁不可静默忽略 |
| [只解析最多 1024 字节的规范三行指针](../../apps/desktop/host/src/git/lfs/objects.rs#L12)，自行处理[过滤协议](../../apps/desktop/host/src/git/lfs/protocol.rs) | **替换格式判定**。用随包客户端对照合法、非规范、扩展指针及普通文本。保留字节核对。转换后的工作文件若与存储对象不同，应按实际存储表示核验，不能误报损坏 | 解析器能力不足不能证明文件无效。有效性以[上游指针检查](https://github.com/git-lfs/git-lfs/blob/main/docs/man/git-lfs-pointer.adoc)和往返结果为准。无法还原时仅标明该版本或该路径未就绪 |
| [仅选 origin，发现 .lfsconfig、独立推送地址等便不提供远端](../../apps/desktop/host/src/git/lfs/resources.rs#L124) | **去掉一律隐藏**。按[原生配置](https://github.com/git-lfs/git-lfs/blob/main/docs/man/git-lfs-config.adoc)分别解析读写目的地。显示最终目标，提交前核对用户选定的目标和对象。无法确认时只暂停该传输 | 未见配置文件存在本身造成冲突。需要覆盖多远端、地址重写、读写分离、目标切换与旧回执，不可删判断后直接使用 origin |
| [URL 白名单及文件传输](../../apps/desktop/host/src/git/lfs/transfer.rs#L8)、[HTTPS 与服务域名](../../apps/desktop/host/src/git/lfs/network.rs#L70)、[Apple 凭据与 SSH 参数](../../apps/desktop/host/src/git/lfs/network/auth.rs#L69) | **替换固定实现，保留授权**。现按地址格式、协议、响应头、同源或几个 GitHub 服务限制，SSH 只做发现，另有限制配置、助手、重试和并发。优先验证原生客户端对企业域名、凭据助手、SSH 设置、纯 SSH、代理及自定义传输的支持。只有在本次选择的对象和凭据去向仍可限定时才切换 | [回环测试](../../apps/desktop/host/src/git/lfs/network/tests.rs#L76)证明须处理跨域、重定向、回验失败、取消和部分响应，不能证明所有非 GitHub 服务都应禁用。原服务验证[仍有缺口](../../openspec/changes/support-git-lfs/verification.md#L158)。禁止直接移除凭据目标核对 |
| [内容、规则与占位检查](../../apps/desktop/host/src/git/lfs/guard.rs#L122)、[历史与填充](../../apps/desktop/host/src/git/lfs/resources.rs#L185) | **保留结果校验**。按版本、属性、对象、长度和摘要验证。填充前重读文件，导出不覆盖。保留历史列表 100 条的展示上限，不能以列表截断认定旧对象不存在 | [实测](../../openspec/changes/support-git-lfs/verification.md#L86)覆盖快进后仍是指针、修改末字节、移出跟踪范围、编辑后拒绝覆盖、缺件补齐后重放 |
| [保留副本](../../apps/desktop/host/src/git/lfs/retained.rs)、[恢复](../../apps/desktop/host/src/git/lfs/restore.rs)、[上传回执](../../apps/desktop/host/src/git/lfs/receipts.rs) | **保留**。释放前保护唯一副本，保留空间检查与临时写入后发布。下载、填充、上传对象、推送引用分别核对；结果未知先询证，不自动重发 | [忽略文件与中断恢复](../../openspec/changes/support-git-lfs/verification.md#L64)、[远端已收件但回验失败](../../openspec/changes/support-git-lfs/verification.md#L133)有具体实验。旧回执和保留路径需向后兼容 |

### 与 Orca 的 LFS 处理对照

按 Orca 的 [`b406cf35a`](https://github.com/stablyai/orca/tree/b406cf35a143a8ce976ed10b1eac05c27bab9816) 核对源码与测试，未运行 Orca 应用。**Sdable 代管的步骤更多，尤其是交付、保留和传输。Orca 日常 Git 路径更接近用户环境，专门处理的范围更小。** 这两项能力需要分别评价。

| 场景 | Orca | 对 Sdable 方案的影响 |
|---|---|---|
| 工作树和提交 | [普通创建](https://github.com/stablyai/orca/blob/b406cf35a143a8ce976ed10b1eac05c27bab9816/src/main/git/worktrees/creation/worktree-add.ts#L79-L153)调用 [Git](https://github.com/stablyai/orca/blob/b406cf35a143a8ce976ed10b1eac05c27bab9816/src/main/git/worktrees/creation/worktree-add-missing-registration.ts#L248-L260)，[写时复制路径](https://github.com/stablyai/orca/blob/b406cf35a143a8ce976ed10b1eac05c27bab9816/src/main/git/worktrees/creation/worktree-cow-add.ts#L122-L164)另有检出处理。[普通提交](https://github.com/stablyai/orca/blob/b406cf35a143a8ce976ed10b1eac05c27bab9816/src/main/git/source-control/mutations/commit-changes.ts#L13-L22)调用 git commit。这些入口未见整体替换 LFS 过滤链 | 普通工作树优先让 Git 和原生 LFS 完成转换。只在交付前验证承诺的文件。不能从 Orca 的普通提交推断其实现了与 Sdable 等价的候选验收 |
| 图片差异与自定义存储 | [读取本地缓存](https://github.com/stablyai/orca/blob/b406cf35a143a8ce976ed10b1eac05c27bab9816/src/main/git/source-control/diffs/git-lfs-image.ts#L79-L149)解析 lfs.storage 并核对长度和摘要。[未命中时回退](https://github.com/stablyai/orca/blob/b406cf35a143a8ce976ed10b1eac05c27bab9816/src/main/git/source-control/diffs/git-blob-read.ts#L235-L254)，[测试](https://github.com/stablyai/orca/blob/b406cf35a143a8ce976ed10b1eac05c27bab9816/src/main/git/source-control/diffs/file-diff.test.ts#L123-L165)覆盖自定义目录、对象错误和缺失 | 优先放开自定义存储的读取。预览缺件只影响该预览。原目录可读不代表 Sdable 可清理共享缓存 |
| 聊天检查点与回退 | [识别标准及别名过滤器](https://github.com/stablyai/orca/blob/b406cf35a143a8ce976ed10b1eac05c27bab9816/src/main/native-chat/checkpoints/git-checkpoint-lfs-filters.ts#L49-L105)，在[检查点临时索引中排除匹配的文件](https://github.com/stablyai/orca/blob/b406cf35a143a8ce976ed10b1eac05c27bab9816/src/main/native-chat/checkpoints/git-checkpoint-lfs-stage.ts#L259-L311)。[回退测试](https://github.com/stablyai/orca/blob/b406cf35a143a8ce976ed10b1eac05c27bab9816/src/main/native-chat/checkpoints/git-checkpoint-safety.test.ts#L323-L363)验证普通代码回退，LFS 文件保留当前内容 | 可借鉴后台操作避免写对象的做法。若用户把素材 A 改成 B，聊天回退可以保留 B。Sdable 验收 B 后还要能取回 B，不能靠跳过 B 宣告验收完整 |
| 传输与恢复 | 在核对的 Orca 工作树、差异和检查点路径中，未找到等价的逐对象上传回执、历史资源导出和释放前保留流程 | Sdable [文件远端走随包客户端，网络走 Host](../../apps/desktop/host/src/git/lfs/transfer.rs#L63)。保留用户选定范围和[按端点、对象记录结果](../../apps/desktop/host/src/git/lfs/receipts.rs)，逐项验证上游能否承担底层实现。没有同等证据时不宣称替换后可靠性更高 |

### 本轮离线对照

使用随包 Git 2.56.1、Git LFS 3.8.1、临时 HOME 和 `lfs.storage=custom-lfs`。本地提交 983,040 字节的合成文件，在两个关联工作树上对照。以下验证原生客户端和单独接入的 Sdable 过滤进程，未改动 Host 的存储准入逻辑。

1. 正常检出得到原件，修改后再次提交产生新指针，旧对象仍能逐字节读回。说明自定义存储与常规工作树可以共用，Sdable 的固定目录假设需要移除。
2. 同一提交以 `GIT_LFS_SKIP_SMUDGE=1` 检出只得到 131 字节指针。两种检出状态都干净。保留交付前内容校验，同时尊重跳过下载的设置。
3. 对再修改且未暂存的文件，确认对应新对象不存在。用 `git --no-optional-locks status --porcelain=v2 --branch -z --untracked-files=all` 先接入 [Sdable 的 process-probe](../../apps/desktop/host/src/git/lfs/objects.rs#L156)，再用原生 LFS。两次输出逐字节相同，均识别修改。前者没有生成新对象，后者创建了与修改内容一致的对象。**保留后台状态读取不写对象的能力。** 这项实验只支持只读探测，无法证明正常暂存、提交、检出都需要自研过滤器。

## 四、保留哪些业务检查

这些约束作用于 Sdable 负责的资源和结果。表中标为“产品契约”的项目没有被当作已有内测事故。

| 保留范围 | 具体依据与边界 |
|---|---|
| [登记](../../apps/desktop/host/src/git/initialization.rs#L21)、[身份](../../apps/desktop/host/src/git/identity.rs#L126)、[受管路径](../../apps/desktop/host/src/git/paths.rs#L44) | 产品契约。只在获准位置初始化，核实真实工作树顶层，裸仓库不能直接充当可编辑工作树。保留 .sdable 控制目录排除、独立分支名、精确 OID 和合法 unborn 状态。来源未提交内容不妨碍从确定提交分配。无需对用户其他工作树施加命名要求 |
| [读取提交文件](../../apps/desktop/host/src/git/committed_files.rs#L120)、[索引](../../apps/desktop/host/src/git/material.rs#L239)与[状态](../../crates/worktree-git/src/status.rs) | 指定文件读取不跟随符号链接或 gitlink 越出请求范围。索引已辨认 gitlink 和链接。UTF-8 路径、索引模式、稀疏检出及子模块完整性要按具体读取验证，未找到需整仓禁用的依据。读失败不能伪装成空仓库或无变更 |
| [工作区占用](../../apps/desktop/host/src/git/coordination.rs)、[同步](../../apps/desktop/host/src/git/synchronization.rs#L231)与[恢复](../../apps/desktop/host/src/git/workspace_recovery.rs#L143) | [同 OID 换分支、冲突变基和残留操作测试](../../apps/desktop/host/src/git/operation/tests.rs)支持写前重新核验绑定、使用者、原生锁和操作现场。同步只处理所属分支，脏状态只阻断受影响写入；保留短时锁重试的原状态核对，拒绝删除未知锁或擅自终止用户变基 |
| [候选、私有索引](../../apps/desktop/host/src/git/acceptance.rs#L81)、[快进集成](../../apps/desktop/host/src/git/integration.rs#L4) | [外部编辑](../../apps/desktop/host/src/git/acceptance/tests/content_preservation.rs)、[残留操作](../../apps/desktop/host/src/git/integration/tests.rs)和[分支变化](../../apps/desktop/host/src/git/integration/tests/material.rs)有回归。保留当前目标分支、准确父提交与树、目标可快进、无未处理冲突、写后回读。目标已推进时从回执恢复。只约束 Sdable 的验收动作 |
| [清理](../../crates/worktree-git/src/cleanup.rs)、[登记与锁](../../crates/worktree-git/src/registration.rs) | [替换目录、外部符号链接](../../apps/desktop/host/src/git/cleanup_tests.rs)、[外部推进引用](../../apps/desktop/host/src/git/observation_tests.rs)和清理中断有证据。保留占用结束、路径与目录身份、反向指针、按旧值删专属引用。只清理原请求所有的部分，不用全库 prune 猜测归属 |
| [随包运行时](../../openspec/specs/managed-toolchain/git-runtime/spec.md)、[进程与 Git 入口](../../apps/desktop/host/src/git.rs#L115) | 产品契约。保留版本与安装校验、非交互执行、超时取消、写入协调。当前平台和发布包裁剪由交付验证单独决定。保留本地读取的 --no-lazy-fetch，[部分克隆缺件实验](../../openspec/changes/support-git-lfs/verification.md#L68)验证没有隐式下载。显式获取走单独授权 |

## 五、建议交付顺序

1. **先让现有项目能准备方案。** 同步修订[现行 Git 规范](../../openspec/specs/execution-workspace/git-operations/spec.md)和仍在变更中的 [LFS 约束](../../openspec/changes/support-git-lfs/specs/execution-workspace/git-operations/spec.md)。把限定调用与获准执行项目代码分开。先补失败后登记、分支和材料回读，再撤销 hooks、include、无值项和闲置驱动准入。验证现有项目无需更改配置、可重试准备，清理不误删已有工作区。
2. **恢复日常 Git 语义。** 移除剩余按配置预判，收窄执行参数，覆盖匹配驱动、签名、验签、同步冲突和继续操作。最终验收提交另测原生提交语义与中断恢复。没有通过这组对照时不宣称提交签名已经支持。
3. **拆除 LFS 的全局替代。** 先普通仓库和未匹配文件，再真实对象和自定义存储，最后替换远端适配。每步跑原生客户端、当前 Host、调整后 Host 三方对照。旧存储、保留副本和回执可读后才移除旧代码，不批量重写仓库或用户配置。
4. **回归与退出。** 每项限制记录触发操作、原生对照、受影响承诺、最窄处理与复测入口。故障保留原生退出状态及脱敏原因，区分未启动、部分完成、结果未知。只在确有具体冲突的环节使用 90903，不能因配置名命中直接报错。出现回归先停对应改动，保留现场，不恢复整个配置黑名单。

### 最小复测清单

- 使用临时 HOME、项目随包 Git 和独立仓库。固定同一提交、配置、工作目录、PATH 和权限。分别运行原生 worktree add 与 [Host 临时材料测试](../../apps/desktop/host/src/commands/change/definition/definition_materials/temporary/tests.rs#L110)。记录命令返回、钩子标记、HEAD、登记、分支、索引、文件及重试结果。
- 14 组条件为未设置、显式默认路径、局部默认覆盖全局自定义、闲置标准 LFS、`.husky/_`、`.husky`、缺失的 `.githooks`、空目录、仅 pre-commit、全局空目录、全局 post-checkout 成功或失败、`/dev/null`、默认目录活跃脚本。再分别加入本地 include、无值布尔项、闲置 smudge。分开验证工作树级配置和配置型 hook，确认不靠路径猜测实际调用。
- 用 [LFS 往返用例](../../apps/desktop/host/src/git/lfs/e2e.rs)、[登记与过滤测试](../../apps/desktop/host/src/git/tests/lfs.rs)、网络回环与现有工作区恢复测试回归。对照已有材料的字节与目标，不以“旧断言通过”替代结果检查。真实服务使用独立授权环境。
- 本轮使用已有桌面测试二进制。扩展、LFS、集成、验收、清理和观察合计选中 68 项，66 项通过，默认忽略两项。其中本地 LFS 完整往返已另行运行通过，未访问私有 GitHub 夹具。上述计数验证现状。新方案的改动和发布包验证尚未执行。
